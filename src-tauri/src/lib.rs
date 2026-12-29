pub mod commands;
pub mod error;
pub mod firmware;
pub mod models;
pub mod qemu;
pub mod usb;

use commands::EmulatorState;

/// Entry point for the Tauri application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(EmulatorState::default())
        .invoke_handler(tauri::generate_handler![
            commands::check_environment,
            commands::list_usb_drives,
            commands::preview_qemu_command,
            commands::start_emulation,
            commands::stop_emulation,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            eprintln!("error while running tauri application: {err}");
        });
}
