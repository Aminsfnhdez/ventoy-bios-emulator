use std::path::PathBuf;

use crate::error::EmulatorError;
use crate::models::FirmwareMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwareFiles {
    pub code_path: PathBuf,
    pub vars_path: Option<PathBuf>,
}

/// Checks whether standard OVMF firmware files can be located on the host.
pub fn is_ovmf_available() -> bool {
    default_ovmf_candidates(std::env::consts::OS)
        .iter()
        .any(|p| p.exists())
}

/// Resolves firmware files required for the requested boot mode.
pub fn resolve_firmware(mode: FirmwareMode) -> Result<Option<FirmwareFiles>, EmulatorError> {
    match mode {
        FirmwareMode::Bios => Ok(None),
        FirmwareMode::Uefi | FirmwareMode::UefiSecureBoot => {
            if let Some(code_path) = default_ovmf_candidates(std::env::consts::OS)
                .into_iter()
                .find(|p| p.exists())
            {
                Ok(Some(FirmwareFiles {
                    code_path,
                    vars_path: None,
                }))
            } else {
                Err(EmulatorError::FirmwareNotFound(
                    "No se encontró OVMF_CODE.fd en las rutas estándar".into(),
                ))
            }
        }
    }
}

/// Returns candidate OVMF code paths by OS.
pub fn default_ovmf_candidates(os: &str) -> Vec<PathBuf> {
    match os {
        "windows" => vec![
            PathBuf::from(r"C:\Program Files\qemu\share\edk2-x86_64-code.fd"),
            PathBuf::from(r"C:\Program Files\qemu\share\OVMF_CODE.fd"),
        ],
        "linux" => vec![
            PathBuf::from("/usr/share/OVMF/OVMF_CODE_4M.fd"),
            PathBuf::from("/usr/share/OVMF/OVMF_CODE.fd"),
            PathBuf::from("/usr/share/edk2/ovmf/OVMF_CODE.fd"),
        ],
        "macos" => vec![
            PathBuf::from("/opt/homebrew/share/qemu/edk2-x86_64-code.fd"),
            PathBuf::from("/usr/local/share/qemu/edk2-x86_64-code.fd"),
        ],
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
    fn returns_candidates_for_supported_platforms() {
        assert!(!default_ovmf_candidates("windows").is_empty());
        assert!(!default_ovmf_candidates("linux").is_empty());
        assert!(!default_ovmf_candidates("macos").is_empty());
    }
}
