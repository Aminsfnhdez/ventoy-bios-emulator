use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirmwareMode {
    Bios,
    Uefi,
    UefiSecureBoot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccelerationMode {
    Auto,
    Whpx,
    Kvm,
    Hvf,
    Tcg,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbDrive {
    pub id: String,
    pub device_path: String,
    pub label: String,
    pub size_bytes: u64,
    pub bus_type: String,
    pub is_removable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootConfig {
    pub device_path: String,
    pub firmware: FirmwareMode,
    pub memory_mb: u32,
    pub cpu_cores: u8,
    pub acceleration: AccelerationMode,
    pub snapshot_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInfo {
    pub os: String,
    pub qemu_available: bool,
    pub qemu_version: Option<String>,
    pub ovmf_available: bool,
    pub is_elevated: bool,
    pub supported_accels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub command_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QemuLogEvent {
    pub stream: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QemuExitEvent {
    pub code: Option<i32>,
}
