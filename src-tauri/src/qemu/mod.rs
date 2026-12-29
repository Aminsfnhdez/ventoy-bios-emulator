use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use crate::error::EmulatorError;
use crate::firmware::FirmwareFiles;
use crate::models::{AccelerationMode, BootConfig, FirmwareMode};
use crate::usb;

/// Finds `qemu-system-x86_64` on PATH or in standard OS installation paths.
pub fn find_qemu_binary() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("qemu-system-x86_64")];
    match std::env::consts::OS {
        "windows" => {
            candidates.push(PathBuf::from(
                r"C:\Program Files\qemu\qemu-system-x86_64.exe",
            ));
        }
        "macos" => {
            candidates.push(PathBuf::from("/opt/homebrew/bin/qemu-system-x86_64"));
            candidates.push(PathBuf::from("/usr/local/bin/qemu-system-x86_64"));
        }
        "linux" => {
            candidates.push(PathBuf::from("/usr/bin/qemu-system-x86_64"));
        }
        _ => {}
    }

    for candidate in candidates {
        if let Ok(out) = Command::new(&candidate).arg("--version").output() {
            if out.status.success() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Detects `qemu-system-x86_64` version string if installed.
pub fn detect_qemu_version() -> Option<String> {
    let bin = find_qemu_binary()?;
    let output = Command::new(bin).arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.lines().next().map(|s| s.trim().to_string())
}

/// Parses supported accelerators from `qemu-system-x86_64 -accel help`.
pub fn parse_available_accels(help_output: &str) -> Vec<String> {
    help_output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("Accelerators"))
        .map(|line| line.to_ascii_lowercase())
        .collect()
}

/// Queries QEMU for supported accelerators, returning `["tcg"]` as safe fallback.
pub fn detect_supported_accels() -> Vec<String> {
    let Some(bin) = find_qemu_binary() else {
        return vec!["tcg".to_string()];
    };
    let Ok(out) = Command::new(bin).args(["-accel", "help"]).output() else {
        return vec!["tcg".to_string()];
    };
    if !out.status.success() {
        return vec!["tcg".to_string()];
    }
    let parsed = parse_available_accels(&String::from_utf8_lossy(&out.stdout));
    if parsed.is_empty() {
        vec!["tcg".to_string()]
    } else {
        parsed
    }
}

/// Resolves the QEMU `-accel` argument, falling back to `tcg` when Auto is
/// selected and the native accelerator is unavailable.
pub fn resolve_acceleration_with_supported(
    accel: AccelerationMode,
    os: &str,
    supported: &[String],
) -> &'static str {
    let preferred = match accel {
        AccelerationMode::Auto => match os {
            "windows" => "whpx",
            "linux" => "kvm",
            "macos" => "hvf",
            _ => "tcg",
        },
        AccelerationMode::Whpx => return "whpx",
        AccelerationMode::Kvm => return "kvm",
        AccelerationMode::Hvf => return "hvf",
        AccelerationMode::Tcg => return "tcg",
    };

    if supported.iter().any(|s| s == preferred) {
        preferred
    } else {
        "tcg"
    }
}

/// Builds a validated argument list for `qemu-system-x86_64`.
pub fn build_qemu_args(
    config: &BootConfig,
    firmware: Option<&FirmwareFiles>,
    os: &str,
    supported_accels: &[String],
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

    let accel = resolve_acceleration_with_supported(config.acceleration, os, supported_accels);
    let accel_arg = if accel == "tcg" {
        "tcg,thread=multi".to_string()
    } else {
        format!("{accel},thread=multi")
    };

    let mut args = vec![
        "-machine".to_string(),
        "q35".to_string(),
        "-accel".to_string(),
        accel_arg,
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
        if let Some(vars_path) = &fw.vars_path {
            args.push("-drive".to_string());
            args.push(format!("if=pflash,format=raw,file={}", vars_path.display()));
        }
    }

    Ok(args)
}

/// Spawns `qemu-system-x86_64` with piped stdout/stderr for live log streaming.
pub fn spawn_qemu(args: &[String]) -> Result<Child, EmulatorError> {
    let bin = find_qemu_binary().ok_or_else(|| {
        EmulatorError::QemuNotFound("No se encontró qemu-system-x86_64 en el sistema".into())
    })?;

    Command::new(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| EmulatorError::QemuNotFound(e.to_string()))
}

#[cfg(test)]
mod tests {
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
        let supported = vec!["tcg".to_string(), "whpx".to_string()];
        let args = build_qemu_args(&cfg, None, "windows", &supported)
            .expect("valid config should succeed");
        assert!(args.contains(&"-snapshot".to_string()));
        assert!(args.iter().any(|a| a == "whpx,thread=multi"));
        assert!(args
            .iter()
            .any(|a| a == r"file=\\.\PhysicalDrive2,format=raw,if=virtio"));
    }

    #[test]
    fn falls_back_to_tcg_when_native_accel_unavailable() {
        let cfg = sample_config(r"\\.\PhysicalDrive2");
        let supported = vec!["tcg".to_string()];
        let args = build_qemu_args(&cfg, None, "windows", &supported).expect("fallback to tcg");
        assert!(args.iter().any(|a| a == "tcg,thread=multi"));
    }

    #[test]
    fn builds_uefi_args_with_ovmf_code_and_vars() {
        let mut cfg = sample_config("/dev/sdb");
        cfg.firmware = FirmwareMode::Uefi;
        let fw = FirmwareFiles {
            code_path: PathBuf::from("/usr/share/OVMF/OVMF_CODE.fd"),
            vars_path: Some(PathBuf::from("/tmp/ventoy_ovmf_vars_1.fd")),
        };
        let supported = vec!["kvm".to_string(), "tcg".to_string()];
        let args =
            build_qemu_args(&cfg, Some(&fw), "linux", &supported).expect("valid uefi config");
        assert!(args.iter().any(|a| a == "kvm,thread=multi"));
        assert!(args
            .iter()
            .any(|a| a == "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE.fd"));
        assert!(args
            .iter()
            .any(|a| a == "if=pflash,format=raw,file=/tmp/ventoy_ovmf_vars_1.fd"));
    }

    #[test]
    fn parses_accel_help_output() {
        let help = "Accelerators supported in QEMU binary:\ntcg\nwhpx\n";
        assert_eq!(parse_available_accels(help), vec!["tcg", "whpx"]);
    }

    #[test]
    fn rejects_non_snapshot_and_unsafe_paths() {
        let mut cfg = sample_config(r"\\.\PhysicalDrive1");
        cfg.snapshot_mode = false;
        assert!(build_qemu_args(&cfg, None, "windows", &["tcg".into()]).is_err());

        let bad_cfg = sample_config(r"C:\Windows");
        assert!(build_qemu_args(&bad_cfg, None, "windows", &["tcg".into()]).is_err());
    }
}
