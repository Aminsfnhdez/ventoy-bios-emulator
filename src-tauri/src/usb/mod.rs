pub mod linux;
pub mod macos;
pub mod windows;

use crate::error::EmulatorError;
use crate::models::UsbDrive;

/// Pure safety predicate: only USB bus, removable, non-system disks are allowed.
pub fn is_safe_usb_drive(bus_type: &str, is_removable: bool, is_system_disk: bool) -> bool {
    !is_system_disk && is_removable && bus_type.eq_ignore_ascii_case("usb")
}

/// Validates that a device path matches the expected raw-disk pattern for the OS.
pub fn validate_device_path_format(os: &str, device_path: &str) -> Result<(), EmulatorError> {
    let trimmed = device_path.trim();
    if trimmed.is_empty() {
        return Err(EmulatorError::UnsafeDevice(
            "La ruta del dispositivo está vacía".into(),
        ));
    }

    let valid = match os {
        "windows" => trimmed
            .strip_prefix(r"\\.\PhysicalDrive")
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())),
        "linux" => trimmed
            .strip_prefix("/dev/sd")
            .is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase())),
        "macos" => trimmed
            .strip_prefix("/dev/rdisk")
            .or_else(|| trimmed.strip_prefix("/dev/disk"))
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())),
        _ => false,
    };

    if !valid {
        return Err(EmulatorError::UnsafeDevice(format!(
            "Formato de dispositivo no permitido para {os}: {trimmed}"
        )));
    }

    Ok(())
}

/// Lists safe removable USB drives for the current operating system.
pub fn list_safe_usb_drives() -> Result<Vec<UsbDrive>, EmulatorError> {
    #[cfg(target_os = "windows")]
    {
        windows::detect_usb_drives()
    }
    #[cfg(target_os = "linux")]
    {
        linux::detect_usb_drives()
    }
    #[cfg(target_os = "macos")]
    {
        macos::detect_usb_drives()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Ok(Vec::new())
    }
}

/// Re-verifies a USB device immediately before launching QEMU.
pub fn verify_usb_device_before_boot(device_path: &str) -> Result<(), EmulatorError> {
    validate_device_path_format(std::env::consts::OS, device_path)?;
    let drives = list_safe_usb_drives()?;
    if !drives.iter().any(|d| d.device_path == device_path) {
        return Err(EmulatorError::UnsafeDevice(format!(
            "El dispositivo {device_path} no está verificado como USB extraíble activo"
        )));
    }
    Ok(())
}

/// Checks whether the current process has elevated privileges.
pub fn is_process_elevated() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_elevated()
    }
    #[cfg(target_os = "linux")]
    {
        linux::is_elevated()
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_elevated()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_removable_usb_non_system_drives() {
        assert!(is_safe_usb_drive("USB", true, false));
        assert!(is_safe_usb_drive("usb", true, false));
        assert!(!is_safe_usb_drive("NVMe", false, true));
        assert!(!is_safe_usb_drive("USB", true, true));
        assert!(!is_safe_usb_drive("SATA", true, false));
        assert!(!is_safe_usb_drive("USB", false, false));
    }

    #[test]
    fn validates_os_device_paths_strictly() {
        assert!(validate_device_path_format("windows", r"\\.\PhysicalDrive2").is_ok());
        assert!(validate_device_path_format("windows", r"\\.\PhysicalDrive0").is_ok());
        assert!(validate_device_path_format("windows", r"C:\").is_err());
        assert!(validate_device_path_format("windows", r"\\.\PhysicalDrive2\Partition1").is_err());

        assert!(validate_device_path_format("linux", "/dev/sdb").is_ok());
        assert!(validate_device_path_format("linux", "/dev/sdb1").is_err());
        assert!(validate_device_path_format("linux", "/dev/nvme0n1").is_err());

        assert!(validate_device_path_format("macos", "/dev/disk2").is_ok());
        assert!(validate_device_path_format("macos", "/dev/rdisk2").is_ok());
        assert!(validate_device_path_format("macos", "/dev/disk2s1").is_err());
    }
}
