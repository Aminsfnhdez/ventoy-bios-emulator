export type FirmwareMode = "bios" | "uefi" | "uefi_secure_boot";

export type AccelerationMode = "auto" | "whpx" | "kvm" | "hvf" | "tcg";

export interface UsbDrive {
  id: string;
  devicePath: string;
  label: string;
  sizeBytes: number;
  busType: string;
  isRemovable: boolean;
}

export interface BootConfig {
  devicePath: string;
  firmware: FirmwareMode;
  memoryMb: number;
  cpuCores: number;
  acceleration: AccelerationMode;
  snapshotMode: boolean;
}

export interface EnvironmentInfo {
  os: string;
  qemuAvailable: boolean;
  qemuVersion: string | null;
  ovmfAvailable: boolean;
  isElevated: boolean;
}

export interface EmulatorStatus {
  running: boolean;
  pid: number | null;
  commandPreview: string | null;
}
