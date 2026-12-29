use std::process::{Child, Command};

use crate::error::EmulatorError;
use crate::firmware::FirmwareFiles;
use crate::models::{AccelerationMode, BootConfig, FirmwareMode};
use crate::usb;

/// Detects `qemu-system-x86_64` version string if installed on PATH.
pub fn detect_qemu_version() -> Option<String> {
    let output = Command::new("qemu-system-x86_64")
        .arg("--version")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.lines().next().map(|s| s.trim().to_string())
}

/// Resolves the QEMU `-accel` argument for the target OS.
pub fn resolve_acceleration(accel: AccelerationMode, os: &str) -> &'static str {
    match accel {
        AccelerationMode::Auto => match os {
            "windows" => "whpx",
            "linux" => "kvm",
            "macos" => "hvf",
            _ => "tcg",
        },
        AccelerationMode::Whpx => "whpx",
        AccelerationMode::Kvm => "kvm",
        AccelerationMode::Hvf => "hvf",
        AccelerationMode::Tcg => "tcg",
    }
}

/// Builds a validated argument list for `qemu-system-x86_64`.
pub fn build_qemu_args(
    config: &BootConfig,
    firmware: Option<&FirmwareFiles>,
    os: &str,
) -> Result<Vec<String>, EmulatorError> {
    usb::validate_device_path_format(os, &config.device_path)?;

    if config.memory_mb < 256 || config.memory_mb > 65536 {
        return Err(EmulatorError::InvalidConfig(
            "La memoria RAM debe estar entre 256 MB y 65536 MB".into(),
        ));
    }
    if config.cpu_cores == 0 || config.cpu_cores > 64 {
        return Err(EmulatorError::InvalidConfig(
            "El número de núcleos CPU debe estar entre 1 y 64".into(),
        ));
    }
    if !config.snapshot_mode {
        return Err(EmulatorError::UnsafeDevice(
            "El modo Snapshot es obligatorio por defecto para proteger el USB físico".into(),
        ));
    }

    let accel = resolve_acceleration(config.acceleration, os);
    let mut args = vec![
        "-machine".to_string(),
        "q35".to_string(),
        "-accel".to_string(),
        format!("{accel},thread=multi"),
        "-m".to_string(),
        config.memory_mb.to_string(),
        "-smp".to_string(),
        config.cpu_cores.to_string(),
        "-boot".to_string(),
        "menu=on".to_string(),
        "-snapshot".to_string(),
        "-drive".to_string(),
        format!("file={},format=raw,if=virtio", config.device_path),
    ];

    if matches!(
        config.firmware,
        FirmwareMode::Uefi | FirmwareMode::UefiSecureBoot
    ) {
        let fw = firmware.ok_or_else(|| {
            EmulatorError::FirmwareNotFound("Faltan archivos OVMF para modo UEFI".into())
        })?;
        args.push("-drive".to_string());
        args.push(format!(
            "if=pflash,format=raw,readonly=on,file={}",
            fw.code_path.display()
        ));
    }

    Ok(args)
}

/// Spawns `qemu-system-x86_64` with the given arguments.
pub fn spawn_qemu(args: &[String]) -> Result<Child, EmulatorError> {
    Command::new("qemu-system-x86_64")
        .args(args)
        .spawn()
        .map_err(|e| EmulatorError::QemuNotFound(e.to_string()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn sample_config(os_path: &str) -> BootConfig {
        BootConfig {
            device_path: os_path.to_string(),
            firmware: FirmwareMode::Bios,
            memory_mb: 2048,
            cpu_cores: 2,
            acceleration: AccelerationMode::Auto,
            snapshot_mode: true,
        }
    }

    #[test]
    fn builds_bios_snapshot_args_for_windows() {
        let cfg = sample_config(r"\\.\PhysicalDrive2");
        let args = build_qemu_args(&cfg, None, "windows").expect("valid config should succeed");
        assert!(args.contains(&"-snapshot".to_string()));
        assert!(args.iter().any(|a| a == "whpx,thread=multi"));
        assert!(args
            .iter()
            .any(|a| a == r"file=\\.\PhysicalDrive2,format=raw,if=virtio"));
    }

    #[test]
    fn builds_uefi_args_with_ovmf_pflash() {
        let mut cfg = sample_config("/dev/sdb");
        cfg.firmware = FirmwareMode::Uefi;
        let fw = FirmwareFiles {
            code_path: PathBuf::from("/usr/share/OVMF/OVMF_CODE.fd"),
            vars_path: None,
        };
        let args = build_qemu_args(&cfg, Some(&fw), "linux").expect("valid uefi config");
        assert!(args.iter().any(|a| a == "kvm,thread=multi"));
        assert!(args
            .iter()
            .any(|a| a == "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE.fd"));
    }

    #[test]
    fn rejects_non_snapshot_and_unsafe_paths() {
        let mut cfg = sample_config(r"\\.\PhysicalDrive1");
        cfg.snapshot_mode = false;
        assert!(build_qemu_args(&cfg, None, "windows").is_err());

        let bad_cfg = sample_config(r"C:\Windows");
        assert!(build_qemu_args(&bad_cfg, None, "windows").is_err());
    }
}
