use std::process::Child;
use std::sync::Mutex;

use tauri::State;

use crate::error::EmulatorError;
use crate::firmware;
use crate::models::{BootConfig, EmulatorStatus, EnvironmentInfo, UsbDrive};
use crate::qemu;
use crate::usb;

#[derive(Default)]
pub struct EmulatorState {
    pub child: Mutex<Option<Child>>,
}

#[tauri::command]
pub fn check_environment() -> EnvironmentInfo {
    let qemu_version = qemu::detect_qemu_version();
    EnvironmentInfo {
        os: std::env::consts::OS.to_string(),
        qemu_available: qemu_version.is_some(),
        qemu_version,
        ovmf_available: firmware::is_ovmf_available(),
        is_elevated: usb::is_process_elevated(),
    }
}

#[tauri::command]
pub fn list_usb_drives() -> Result<Vec<UsbDrive>, EmulatorError> {
    usb::list_safe_usb_drives()
}

#[tauri::command]
pub fn start_emulation(
    state: State<'_, EmulatorState>,
    config: BootConfig,
) -> Result<EmulatorStatus, EmulatorError> {
    let mut guard = state
        .child
        .lock()
        .map_err(|_| EmulatorError::ProcessError("Estado interno bloqueado".into()))?;

    if let Some(existing) = guard.as_mut() {
        if existing
            .try_wait()
            .map_err(|e| EmulatorError::ProcessError(e.to_string()))?
            .is_none()
        {
            return Err(EmulatorError::AlreadyRunning);
        }
        *guard = None;
    }

    usb::verify_usb_device_before_boot(&config.device_path)?;
    let fw_paths = firmware::resolve_firmware(config.firmware)?;
    let args = qemu::build_qemu_args(&config, fw_paths.as_ref(), std::env::consts::OS)?;
    let preview = format!("qemu-system-x86_64 {}", args.join(" "));

    let child = qemu::spawn_qemu(&args)?;
    let pid = child.id();
    *guard = Some(child);

    Ok(EmulatorStatus {
        running: true,
        pid: Some(pid),
        command_preview: Some(preview),
    })
}

#[tauri::command]
pub fn stop_emulation(state: State<'_, EmulatorState>) -> Result<EmulatorStatus, EmulatorError> {
    let mut guard = state
        .child
        .lock()
        .map_err(|_| EmulatorError::ProcessError("Estado interno bloqueado".into()))?;

    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }

    Ok(EmulatorStatus {
        running: false,
        pid: None,
        command_preview: None,
    })
}
