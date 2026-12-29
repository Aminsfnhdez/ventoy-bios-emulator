use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::Child;
use std::sync::Mutex;
use std::thread;

use tauri::{AppHandle, Emitter, State};

use crate::error::EmulatorError;
use crate::firmware;
use crate::models::{
    BootConfig, EmulatorStatus, EnvironmentInfo, FirmwareMode, QemuExitEvent, QemuLogEvent,
    UsbDrive,
};
use crate::qemu;
use crate::usb;

#[derive(Default)]
pub struct EmulatorState {
    pub child: Mutex<Option<Child>>,
    pub temp_vars_path: Mutex<Option<PathBuf>>,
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
        supported_accels: qemu::detect_supported_accels(),
    }
}

#[tauri::command]
pub fn list_usb_drives() -> Result<Vec<UsbDrive>, EmulatorError> {
    usb::list_safe_usb_drives()
}

#[tauri::command]
pub fn preview_qemu_command(config: BootConfig) -> Result<String, EmulatorError> {
    let placeholder_fw = match config.firmware {
        FirmwareMode::Bios => None,
        FirmwareMode::Uefi | FirmwareMode::UefiSecureBoot => {
            let secure = matches!(config.firmware, FirmwareMode::UefiSecureBoot);
            let pair = firmware::default_ovmf_pairs(std::env::consts::OS, secure)
                .into_iter()
                .find(|p| p.code.exists())
                .or_else(|| {
                    firmware::default_ovmf_pairs(std::env::consts::OS, secure)
                        .into_iter()
                        .next()
                });
            pair.map(|p| firmware::FirmwareFiles {
                code_path: p.code,
                vars_path: p.vars,
            })
        }
    };

    let supported = qemu::detect_supported_accels();
    let args = qemu::build_qemu_args(
        &config,
        placeholder_fw.as_ref(),
        std::env::consts::OS,
        &supported,
    )?;
    Ok(format!("qemu-system-x86_64 {}", args.join(" ")))
}

fn spawn_log_reader<R: std::io::Read + Send + 'static>(
    app: AppHandle,
    stream_name: &'static str,
    reader: R,
    emit_exit_on_eof: bool,
) {
    thread::spawn(move || {
        let buf = BufReader::new(reader);
        for line in buf.lines().map_while(Result::ok) {
            let _ = app.emit(
                "qemu-log",
                QemuLogEvent {
                    stream: stream_name.to_string(),
                    line,
                },
            );
        }
        if emit_exit_on_eof {
            let _ = app.emit("qemu-exit", QemuExitEvent { code: None });
        }
    });
}

#[tauri::command]
pub fn start_emulation(
    app: AppHandle,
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

    if let Ok(mut vars_guard) = state.temp_vars_path.lock() {
        firmware::cleanup_temp_vars(vars_guard.take().as_deref());
    }

    usb::verify_usb_device_before_boot(&config.device_path)?;
    let fw_paths = firmware::resolve_firmware(config.firmware)?;
    let supported = qemu::detect_supported_accels();
    let args = qemu::build_qemu_args(&config, fw_paths.as_ref(), std::env::consts::OS, &supported)?;
    let preview = format!("qemu-system-x86_64 {}", args.join(" "));

    let mut child = match qemu::spawn_qemu(&args) {
        Ok(child) => child,
        Err(err) => {
            if let Some(fw) = fw_paths.as_ref() {
                firmware::cleanup_temp_vars(fw.vars_path.as_deref());
            }
            return Err(err);
        }
    };

    if let Some(fw) = fw_paths {
        if let Ok(mut vars_guard) = state.temp_vars_path.lock() {
            *vars_guard = fw.vars_path;
        }
    }

    if let Some(stdout) = child.stdout.take() {
        spawn_log_reader(app.clone(), "stdout", stdout, false);
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_log_reader(app.clone(), "stderr", stderr, true);
    }

    let pid = child.id();
    *guard = Some(child);

    let _ = app.emit(
        "qemu-log",
        QemuLogEvent {
            stream: "system".to_string(),
            line: format!("Iniciado PID {pid}: {preview}"),
        },
    );

    Ok(EmulatorStatus {
        running: true,
        pid: Some(pid),
        command_preview: Some(preview),
    })
}

#[tauri::command]
pub fn stop_emulation(
    app: AppHandle,
    state: State<'_, EmulatorState>,
) -> Result<EmulatorStatus, EmulatorError> {
    let mut exit_code = None;
    let mut guard = state
        .child
        .lock()
        .map_err(|_| EmulatorError::ProcessError("Estado interno bloqueado".into()))?;

    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        if let Ok(status) = child.wait() {
            exit_code = status.code();
        }
    }

    if let Ok(mut vars_guard) = state.temp_vars_path.lock() {
        firmware::cleanup_temp_vars(vars_guard.take().as_deref());
    }

    let _ = app.emit("qemu-exit", QemuExitEvent { code: exit_code });

    Ok(EmulatorStatus {
        running: false,
        pid: None,
        command_preview: None,
    })
}
