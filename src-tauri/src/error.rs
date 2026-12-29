use serde::Serialize;
use thiserror::Error;

/// Typed errors returned by backend commands and core modules.
#[derive(Debug, Error)]
pub enum EmulatorError {
    #[error("Dispositivo inválido o bloqueado por seguridad: {0}")]
    UnsafeDevice(String),

    #[error("Configuración de arranque inválida: {0}")]
    InvalidConfig(String),

    #[error("QEMU no está disponible en el sistema: {0}")]
    QemuNotFound(String),

    #[error("Firmware UEFI/OVMF no disponible: {0}")]
    FirmwareNotFound(String),

    #[error("El emulador ya se encuentra en ejecución")]
    AlreadyRunning,

    #[error("Error al gestionar el proceso QEMU: {0}")]
    ProcessError(String),
}

impl Serialize for EmulatorError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
