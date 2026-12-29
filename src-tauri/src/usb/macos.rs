use serde::Deserialize;

use crate::error::EmulatorError;
use crate::models::UsbDrive;
use crate::usb::is_safe_usb_drive;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiskutilInfoJson {
    device_identifier: Option<String>,
    device_node: Option<String>,
    media_name: Option<String>,
    total_size: Option<u64>,
    bus_protocol: Option<String>,
    removable_media: Option<bool>,
    internal: Option<bool>,
}

/// Parses JSON converted from `diskutil info -plist /dev/diskN` via `plutil -convert json -o - -`.
pub fn parse_macos_disk_info_json(raw_json: &str) -> Result<Option<UsbDrive>, EmulatorError> {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let info: DiskutilInfoJson = serde_json::from_str(trimmed).map_err(|e| {
        EmulatorError::ProcessError(format!("Error al parsear salida de diskutil: {e}"))
    })?;

    let bus = info.bus_protocol.as_deref().unwrap_or("");
    let is_removable = info.removable_media.unwrap_or(false);
    let is_internal = info.internal.unwrap_or(true);
    let size_bytes = info.total_size.unwrap_or(0);

    if is_safe_usb_drive(bus, is_removable, is_internal) && size_bytes > 0 {
        let id = info.device_identifier.unwrap_or_else(|| "disk".to_string());
        let device_path = info.device_node.unwrap_or_else(|| format!("/dev/{id}"));
        let label = info
            .media_name
            .unwrap_or_else(|| id.clone())
            .trim()
            .to_string();

        return Ok(Some(UsbDrive {
            id: format!("macos-{id}"),
            device_path,
            label,
            size_bytes,
            bus_type: "USB".to_string(),
            is_removable: true,
        }));
    }

    Ok(None)
}

#[cfg(target_os = "macos")]
pub fn detect_usb_drives() -> Result<Vec<UsbDrive>, EmulatorError> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let list_out = Command::new("diskutil")
        .args(["list", "external", "physical"])
        .output()
        .map_err(|e| EmulatorError::ProcessError(format!("No se pudo ejecutar diskutil: {e}")))?;

    if !list_out.status.success() {
        return Ok(Vec::new());
    }

    let text = String::from_utf8_lossy(&list_out.stdout);
    let mut drives = Vec::new();

    for line in text.lines() {
        let token = line.split_whitespace().next().unwrap_or("");
        if token.starts_with("/dev/disk") {
            let plist_out = Command::new("diskutil")
                .args(["info", "-plist", token])
                .output();

            if let Ok(plist) = plist_out {
                if plist.status.success() {
                    if let Ok(mut plutil) = Command::new("plutil")
                        .args(["-convert", "json", "-o", "-", "-"])
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn()
                    {
                        if let Some(mut stdin) = plutil.stdin.take() {
                            let _ = stdin.write_all(&plist.stdout);
                        }
                        if let Ok(json_out) = plutil.wait_with_output() {
                            if json_out.status.success() {
                                let json_str = String::from_utf8_lossy(&json_out.stdout);
                                if let Ok(Some(drive)) = parse_macos_disk_info_json(&json_str) {
                                    drives.push(drive);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(drives)
}

#[cfg(target_os = "macos")]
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
    fn accepts_external_removable_usb_and_rejects_internal() {
        let usb_json = r#"{
            "DeviceIdentifier": "disk2",
            "DeviceNode": "/dev/disk2",
            "MediaName": "Kingston DataTraveler",
            "TotalSize": 64000000000,
            "BusProtocol": "USB",
            "RemovableMedia": true,
            "Internal": false
        }"#;
        let drive = parse_macos_disk_info_json(usb_json)
            .expect("valid json")
            .expect("should accept usb");
        assert_eq!(drive.device_path, "/dev/disk2");

        let internal_json = r#"{
            "DeviceIdentifier": "disk0",
            "DeviceNode": "/dev/disk0",
            "MediaName": "APPLE SSD",
            "TotalSize": 500000000000,
            "BusProtocol": "Apple Fabric",
            "RemovableMedia": false,
            "Internal": true
        }"#;
        assert!(parse_macos_disk_info_json(internal_json)
            .expect("valid json")
            .is_none());
    }
}
