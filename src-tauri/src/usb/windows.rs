use serde::Deserialize;

use crate::error::EmulatorError;
use crate::models::UsbDrive;
use crate::usb::is_safe_usb_drive;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WinDiskEntry {
    number: u32,
    friendly_name: Option<String>,
    size: Option<u64>,
    bus_type: Option<String>,
    is_system: Option<bool>,
    is_boot: Option<bool>,
}

/// Parses JSON output from `Get-Disk | Select-Object ... | ConvertTo-Json`.
/// Accepts both a JSON array and a single JSON object (PowerShell 5.1 behavior).
pub fn parse_windows_disks_json(raw_json: &str) -> Result<Vec<UsbDrive>, EmulatorError> {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let entries: Vec<WinDiskEntry> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).map_err(|e| {
            EmulatorError::ProcessError(format!("Error al parsear discos de Windows: {e}"))
        })?
    } else {
        let single: WinDiskEntry = serde_json::from_str(trimmed).map_err(|e| {
            EmulatorError::ProcessError(format!("Error al parsear disco de Windows: {e}"))
        })?;
        vec![single]
    };

    let mut drives = Vec::new();
    for disk in entries {
        let bus = disk.bus_type.as_deref().unwrap_or("");
        let is_system = disk.is_system.unwrap_or(true) || disk.is_boot.unwrap_or(true);
        let size_bytes = disk.size.unwrap_or(0);
        // On Windows, BusType == "USB" and !IsSystem && !IsBoot identifies safe removable USB drives.
        let is_removable = bus.eq_ignore_ascii_case("usb");

        if is_safe_usb_drive(bus, is_removable, is_system) && size_bytes > 0 {
            let device_path = format!(r"\\.\PhysicalDrive{}", disk.number);
            let label = disk
                .friendly_name
                .unwrap_or_else(|| format!("USB Drive {}", disk.number))
                .trim()
                .to_string();

            drives.push(UsbDrive {
                id: format!("win-disk-{}", disk.number),
                device_path,
                label,
                size_bytes,
                bus_type: "USB".to_string(),
                is_removable: true,
            });
        }
    }

    Ok(drives)
}

#[cfg(target_os = "windows")]
pub fn detect_usb_drives() -> Result<Vec<UsbDrive>, EmulatorError> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-Disk | Select-Object Number,FriendlyName,Size,BusType,IsSystem,IsBoot | ConvertTo-Json -Compress",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            EmulatorError::ProcessError(format!("No se pudo consultar Get-Disk: {e}"))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(EmulatorError::ProcessError(format!(
            "Get-Disk falló: {}",
            stderr.trim()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_windows_disks_json(&stdout)
}

#[cfg(target_os = "windows")]
pub fn is_elevated() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    Command::new("whoami")
        .arg("/groups")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            // High Mandatory Level SID indicates Administrator elevation on Windows.
            text.contains("S-1-16-12288")
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_out_system_nvme_and_sata_disks() {
        let sample = r#"[
            {"Number":0,"FriendlyName":"ST1000LM035","Size":1000204886016,"BusType":"SATA","IsSystem":false,"IsBoot":false},
            {"Number":1,"FriendlyName":"WDC PC SN530","Size":512110190592,"BusType":"NVMe","IsSystem":true,"IsBoot":true},
            {"Number":2,"FriendlyName":"Msft Virtual Disk","Size":33554432,"BusType":"File Backed Virtual","IsSystem":false,"IsBoot":false},
            {"Number":3,"FriendlyName":"Flash Disk 3.0","Size":125829120000,"BusType":"USB","IsSystem":false,"IsBoot":false}
        ]"#;

        let drives = parse_windows_disks_json(sample).expect("valid json");
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].device_path, r"\\.\PhysicalDrive3");
        assert_eq!(drives[0].label, "Flash Disk 3.0");
        assert_eq!(drives[0].size_bytes, 125_829_120_000);
    }

    #[test]
    fn handles_single_object_json_from_powershell() {
        let sample = r#"{"Number":4,"FriendlyName":"Ventoy USB","Size":32000000000,"BusType":"USB","IsSystem":false,"IsBoot":false}"#;
        let drives = parse_windows_disks_json(sample).expect("single object json");
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].device_path, r"\\.\PhysicalDrive4");
    }

    #[test]
    fn rejects_usb_marked_as_system_or_boot() {
        let sample = r#"[{"Number":1,"FriendlyName":"Windows To Go","Size":64000000000,"BusType":"USB","IsSystem":true,"IsBoot":false}]"#;
        let drives = parse_windows_disks_json(sample).expect("valid json");
        assert!(drives.is_empty());
    }
}
