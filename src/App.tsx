import { useEffect, useState } from "react";
import {
  checkEnvironment,
  listUsbDrives,
  startEmulation,
  stopEmulation,
} from "./api/tauri";
import type {
  BootConfig,
  EmulatorStatus,
  EnvironmentInfo,
  FirmwareMode,
  UsbDrive,
} from "./types/emulator";

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const gb = bytes / (1024 * 1024 * 1024);
  return `${gb.toFixed(1)} GB`;
}

export function App() {
  const [env, setEnv] = useState<EnvironmentInfo | null>(null);
  const [drives, setDrives] = useState<UsbDrive[]>([]);
  const [selectedPath, setSelectedPath] = useState<string>("");
  const [firmware, setFirmware] = useState<FirmwareMode>("uefi");
  const [memoryMb, setMemoryMb] = useState<number>(2048);
  const [cpuCores, setCpuCores] = useState<number>(2);
  const [status, setStatus] = useState<EmulatorStatus>({
    running: false,
    pid: null,
    commandPreview: null,
  });
  const [error, setError] = useState<string | null>(null);

  const refreshAll = async () => {
    setError(null);
    try {
      const [envInfo, usbList] = await Promise.all([
        checkEnvironment(),
        listUsbDrives(),
      ]);
      setEnv(envInfo);
      setDrives(usbList);
      if (usbList.length > 0 && !selectedPath) {
        setSelectedPath(usbList[0].devicePath);
      }
    } catch (err) {
      setError(String(err));
    }
  };

  useEffect(() => {
    void refreshAll();
  }, []);

  const handleStart = async () => {
    if (!selectedPath) {
      setError("Selecciona una unidad USB extraíble antes de iniciar.");
      return;
    }
    setError(null);
    const config: BootConfig = {
      devicePath: selectedPath,
      firmware,
      memoryMb,
      cpuCores,
      acceleration: "auto",
      snapshotMode: true,
    };
    try {
      const nextStatus = await startEmulation(config);
      setStatus(nextStatus);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleStop = async () => {
    setError(null);
    try {
      const nextStatus = await stopEmulation();
      setStatus(nextStatus);
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <main className="container">
      <header className="header">
        <h1>Ventoy BIOS/UEFI Emulator</h1>
        <p className="subtitle">
          Prueba unidades USB booteables en modo Snapshot seguro (sin escritura física).
        </p>
      </header>

      {error && <div className="alert error">{error}</div>}

      <section className="card">
        <h2>Estado del Entorno</h2>
        {env ? (
          <ul className="status-list">
            <li>SO: <strong>{env.os}</strong></li>
            <li>QEMU: <strong>{env.qemuAvailable ? env.qemuVersion ?? "Disponible" : "No detectado"}</strong></li>
            <li>OVMF (UEFI): <strong>{env.ovmfAvailable ? "Disponible" : "No detectado"}</strong></li>
            <li>Privilegios elevados: <strong>{env.isElevated ? "Sí" : "No"}</strong></li>
          </ul>
        ) : (
          <p>Comprobando entorno...</p>
        )}
      </section>

      <section className="card">
        <div className="card-header">
          <h2>Unidad USB (Ventoy)</h2>
          <button type="button" onClick={() => void refreshAll()}>
            Actualizar
          </button>
        </div>
        {drives.length === 0 ? (
          <p className="muted">No se detectaron unidades USB extraíbles.</p>
        ) : (
          <select
            value={selectedPath}
            onChange={(e) => setSelectedPath(e.target.value)}
            aria-label="Seleccionar unidad USB"
          >
            {drives.map((drive) => (
              <option key={drive.id} value={drive.devicePath}>
                {drive.label} ({drive.devicePath}) — {formatBytes(drive.sizeBytes)}
              </option>
            ))}
          </select>
        )}
      </section>

      <section className="card">
        <h2>Configuración de Arranque</h2>
        <div className="grid">
          <label>
            Firmware
            <select
              value={firmware}
              onChange={(e) => setFirmware(e.target.value as FirmwareMode)}
            >
              <option value="bios">BIOS Legacy (SeaBIOS)</option>
              <option value="uefi">UEFI (OVMF)</option>
              <option value="uefi_secure_boot">UEFI + Secure Boot</option>
            </select>
          </label>
          <label>
            RAM (MB)
            <input
              type="number"
              min={512}
              max={16384}
              step={512}
              value={memoryMb}
              onChange={(e) => setMemoryMb(Number(e.target.value))}
            />
          </label>
          <label>
            Núcleos CPU
            <input
              type="number"
              min={1}
              max={16}
              value={cpuCores}
              onChange={(e) => setCpuCores(Number(e.target.value))}
            />
          </label>
        </div>
      </section>

      <section className="actions">
        <button
          type="button"
          className="primary"
          disabled={status.running || !selectedPath}
          onClick={() => void handleStart()}
        >
          Iniciar Emulación
        </button>
        <button
          type="button"
          disabled={!status.running}
          onClick={() => void handleStop()}
        >
          Detener
        </button>
      </section>
    </main>
  );
}
