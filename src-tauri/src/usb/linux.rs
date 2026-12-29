use serde::Deserialize;

use crate::error::EmulatorError;
use crate::models::UsbDrive;
use crate::usb::is_safe_usb_drive;

#[derive(Debug, Deserialize)]
struct LsblkResponse {
    blockdevices: Vec<LsblkDevice>,
}

#[derive(Debug, Deserialize)]
struct LsblkDevice {
    name: String,
    path: Option<String>,
    model: Option<String>,
    size: Option<u64>,
    tran: Option<String>,
    rm: Option<bool>,
}

/// Parses JSON output from `lsblk -J -b -d -o NAME,PATH,MODEL,SIZE,TRAN,RM`.
pub fn parse_linux_lsblk_json(raw_json: &str) -> Result<Vec<UsbDrive>, EmulatorError> {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let parsed: LsblkResponse = serde_json::from_str(trimmed).map_err(|e| {
        EmulatorError::ProcessError(format!("Error al parsear salida de lsblk: {e}"))
    })?;

    let mut drives = Vec::new();
    for dev in parsed.blockdevices {
        let tran = dev.tran.as_deref().unwrap_or("");
        let rm = dev.rm.unwrap_or(false);
        let size_bytes = dev.size.unwrap_or(0);
        let device_path = dev.path.unwrap_or_else(|| format!("/dev/{}", dev.name));

        if is_safe_usb_drive(tran, rm, false) && size_bytes > 0 {
            let label = dev
                .model
                .unwrap_or_else(|| dev.name.clone())
                .trim()
                .to_string();

            drives.push(UsbDrive {
                id: format!("linux-{}", dev.name),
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

#[cfg(target_os = "linux")]
pub fn detect_usb_drives() -> Result<Vec<UsbDrive>, EmulatorError> {
    use std::process::Command;

    let output = Command::new("lsblk")
        .args(["-J", "-b", "-d", "-o", "NAME,PATH,MODEL,SIZE,TRAN,RM"])
        .output()
        .map_err(|e| EmulatorError::ProcessError(format!("No se pudo ejecutar lsblk: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(EmulatorError::ProcessError(format!(
            "lsblk falló: {}",
            stderr.trim()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_linux_lsblk_json(&stdout)
}

#[cfg(target_os = "linux")]
pub fn is_elevated() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim() == "0")
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_only_removable_usb_devices_from_lsblk() {
        let sample = r#"{
            "blockdevices": [
                {"name": "nvme0n1", "path": "/dev/nvme0n1", "model": "Samsung SSD", "size": 512110190592, "tran": "nvme", "rm": false},
                {"name": "sda", "path": "/dev/sda", "model": "Internal HDD", "size": 1000204886016, "tran": "sata", "rm": false},
                {"name": "sdb", "path": "/dev/sdb", "model": "SanDisk Ultra", "size": 31000000000, "tran": "usb", "rm": true}
            ]
        }"#;

        let drives = parse_linux_lsblk_json(sample).expect("valid lsblk json");
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].device_path, "/dev/sdb");
        assert_eq!(drives[0].label, "SanDisk Ultra");
    }
}
