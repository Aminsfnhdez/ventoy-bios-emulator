use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::EmulatorError;
use crate::models::FirmwareMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OvmfPair {
    pub code: PathBuf,
    pub vars: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwareFiles {
    pub code_path: PathBuf,
    pub vars_path: Option<PathBuf>,
}

/// Checks whether standard OVMF firmware files can be located on the host.
pub fn is_ovmf_available() -> bool {
    default_ovmf_pairs(std::env::consts::OS, false)
        .iter()
        .any(|p| p.code.exists())
}

/// Copies an OVMF_VARS template to a per-session temporary file so UEFI NVRAM
/// writes never mutate the host's firmware template.
pub fn prepare_temp_vars(
    vars_template: &Path,
    temp_dir: &Path,
    session_id: &str,
) -> Result<PathBuf, EmulatorError> {
    let dest = temp_dir.join(format!("ventoy_ovmf_vars_{session_id}.fd"));
    fs::copy(vars_template, &dest).map_err(|e| {
        EmulatorError::FirmwareNotFound(format!(
            "No se pudo copiar OVMF_VARS a {}: {e}",
            dest.display()
        ))
    })?;
    Ok(dest)
}

/// Removes a temporary OVMF_VARS file if present.
pub fn cleanup_temp_vars(path: Option<&Path>) {
    if let Some(p) = path {
        let _ = fs::remove_file(p);
    }
}

/// Resolves firmware files required for the requested boot mode, creating a
/// temporary writable copy of `OVMF_VARS` when available.
pub fn resolve_firmware(mode: FirmwareMode) -> Result<Option<FirmwareFiles>, EmulatorError> {
    match mode {
        FirmwareMode::Bios => Ok(None),
        FirmwareMode::Uefi | FirmwareMode::UefiSecureBoot => {
            let secure_boot = matches!(mode, FirmwareMode::UefiSecureBoot);
            let pair = default_ovmf_pairs(std::env::consts::OS, secure_boot)
                .into_iter()
                .find(|p| p.code.exists())
                .ok_or_else(|| {
                    EmulatorError::FirmwareNotFound(
                        "No se encontró OVMF_CODE.fd en las rutas estándar".into(),
                    )
                })?;

            let vars_path = match pair.vars.filter(|v| v.exists()) {
                Some(vars_tpl) => {
                    let millis = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0);
                    let temp_vars =
                        prepare_temp_vars(&vars_tpl, &std::env::temp_dir(), &millis.to_string())?;
                    Some(temp_vars)
                }
                None => None,
            };

            Ok(Some(FirmwareFiles {
                code_path: pair.code,
                vars_path,
            }))
        }
    }
}

/// Returns candidate OVMF (code, vars) pairs by OS and Secure Boot mode.
pub fn default_ovmf_pairs(os: &str, secure_boot: bool) -> Vec<OvmfPair> {
    match os {
        "windows" => {
            let base = Path::new(r"C:\Program Files\qemu\share");
            if secure_boot {
                vec![
                    OvmfPair {
                        code: base.join("edk2-x86_64-secure-code.fd"),
                        vars: Some(base.join("edk2-i386-vars.fd")),
                    },
                    OvmfPair {
                        code: base.join("OVMF_CODE.secboot.fd"),
                        vars: Some(base.join("OVMF_VARS.secboot.fd")),
                    },
                ]
            } else {
                vec![
                    OvmfPair {
                        code: base.join("edk2-x86_64-code.fd"),
                        vars: Some(base.join("edk2-i386-vars.fd")),
                    },
                    OvmfPair {
                        code: base.join("OVMF_CODE.fd"),
                        vars: Some(base.join("OVMF_VARS.fd")),
                    },
                ]
            }
        }
        "linux" => {
            if secure_boot {
                vec![
                    OvmfPair {
                        code: PathBuf::from("/usr/share/OVMF/OVMF_CODE_4M.secboot.fd"),
                        vars: Some(PathBuf::from("/usr/share/OVMF/OVMF_VARS_4M.ms.fd")),
                    },
                    OvmfPair {
                        code: PathBuf::from("/usr/share/OVMF/OVMF_CODE.secboot.fd"),
                        vars: Some(PathBuf::from("/usr/share/OVMF/OVMF_VARS.secboot.fd")),
                    },
                ]
            } else {
                vec![
                    OvmfPair {
                        code: PathBuf::from("/usr/share/OVMF/OVMF_CODE_4M.fd"),
                        vars: Some(PathBuf::from("/usr/share/OVMF/OVMF_VARS_4M.fd")),
                    },
                    OvmfPair {
                        code: PathBuf::from("/usr/share/OVMF/OVMF_CODE.fd"),
                        vars: Some(PathBuf::from("/usr/share/OVMF/OVMF_VARS.fd")),
                    },
                    OvmfPair {
                        code: PathBuf::from("/usr/share/edk2/ovmf/OVMF_CODE.fd"),
                        vars: Some(PathBuf::from("/usr/share/edk2/ovmf/OVMF_VARS.fd")),
                    },
                ]
            }
        }
        "macos" => {
            let code_name = if secure_boot {
                "edk2-x86_64-secure-code.fd"
            } else {
                "edk2-x86_64-code.fd"
            };
            vec![
                OvmfPair {
                    code: PathBuf::from("/opt/homebrew/share/qemu").join(code_name),
                    vars: Some(PathBuf::from("/opt/homebrew/share/qemu/edk2-i386-vars.fd")),
                },
                OvmfPair {
                    code: PathBuf::from("/usr/local/share/qemu").join(code_name),
                    vars: Some(PathBuf::from("/usr/local/share/qemu/edk2-i386-vars.fd")),
                },
            ]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bios_mode_requires_no_external_firmware() {
        let res = resolve_firmware(FirmwareMode::Bios);
        assert!(matches!(res, Ok(None)));
    }

    #[test]
    fn returns_secure_and_standard_candidates_for_supported_platforms() {
        let win_std = default_ovmf_pairs("windows", false);
        let win_sec = default_ovmf_pairs("windows", true);
        assert!(!win_std.is_empty());
        assert!(win_sec[0].code.to_string_lossy().contains("secure"));
        assert!(!default_ovmf_pairs("linux", false).is_empty());
        assert!(!default_ovmf_pairs("macos", false).is_empty());
    }

    #[test]
    fn copies_and_cleans_up_temp_ovmf_vars() {
        let dir = std::env::temp_dir().join("ventoy_fw_test");
        let _ = fs::create_dir_all(&dir);
        let tpl = dir.join("OVMF_VARS_tpl.fd");
        fs::write(&tpl, b"ovmf-vars-test").expect("write template");

        let copied = prepare_temp_vars(&tpl, &dir, "unit1").expect("copy vars");
        assert!(copied.exists());
        assert_eq!(fs::read(&copied).expect("read copy"), b"ovmf-vars-test");

        cleanup_temp_vars(Some(&copied));
        assert!(!copied.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
