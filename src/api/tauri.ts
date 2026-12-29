import { invoke } from "@tauri-apps/api/core";
import type {
  BootConfig,
  EmulatorStatus,
  EnvironmentInfo,
  UsbDrive,
} from "../types/emulator";

export async function checkEnvironment(): Promise<EnvironmentInfo> {
  return invoke<EnvironmentInfo>("check_environment");
}

export async function listUsbDrives(): Promise<UsbDrive[]> {
  return invoke<UsbDrive[]>("list_usb_drives");
}

export async function previewQemuCommand(config: BootConfig): Promise<string> {
  return invoke<string>("preview_qemu_command", { config });
}

export async function startEmulation(config: BootConfig): Promise<EmulatorStatus> {
  return invoke<EmulatorStatus>("start_emulation", { config });
}

export async function stopEmulation(): Promise<EmulatorStatus> {
  return invoke<EmulatorStatus>("stop_emulation");
}
