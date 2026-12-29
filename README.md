# Ventoy BIOS/UEFI Emulator

Aplicación de escritorio multiplataforma para **Windows 11 (prioritario)**, **Linux** y **macOS** que emula el arranque **BIOS Legacy** y **UEFI** de un PC real mediante **QEMU**, diseñada para probar memorias USB booteables creadas con **Ventoy** sin riesgo de alterar los datos de la unidad.

---

## Características principales

- **Modos de arranque:**
  - **BIOS Legacy** (SeaBIOS integrado en QEMU).
  - **UEFI** y **UEFI + Secure Boot** (OVMF / EDK2 con copia temporal de `OVMF_VARS` por sesión).
- **Seguridad e integridad de discos:**
  - Filtra exclusivamente unidades **USB extraíbles** verificadas a nivel de sistema operativo (`Get-Disk` en Windows, `lsblk` en Linux, `diskutil` en macOS), bloqueando discos del sistema e internos.
  - Re-valida el dispositivo justo antes de lanzar QEMU.
  - Ejecuta QEMU con `-snapshot` por defecto, redirigiendo cualquier escritura a un archivo temporal sin escribir jamás en el USB físico.
- **Aceleración por hardware con fallback automático:**
  - Usa `whpx` (Windows 11), `kvm` (Linux) o `hvf` (macOS) cuando están disponibles, con fallback automático a `tcg`.
- **Inspección y diagnóstico:**
  - Previsualización del comando `qemu-system-x86_64` generado y consola de logs (`stdout`/`stderr`) en tiempo real.

---

## Requisitos previos

- **Node.js** y **pnpm**
- **Rust** (`rustc`, `cargo`) y dependencias del sistema para **Tauri v2**
- **QEMU** (`qemu-system-x86_64`) y firmware **OVMF / EDK2** — consulta la guía de instalación en [docs/setup-qemu-ovmf.md](docs/setup-qemu-ovmf.md)

---

## Desarrollo y pruebas

1. Instalar dependencias del frontend:
   ```bash
   pnpm install
   ```
2. Ejecutar en modo desarrollo:
   ```bash
   pnpm tauri dev
   ```
   > **Nota (Windows 11):** Para que QEMU pueda leer `\\.\PhysicalDriveN` en modo `-snapshot`, ejecuta la terminal como **Administrador**.
3. Validaciones de calidad:
   ```bash
   pnpm build
   ```
   ```powershell
   Push-Location src-tauri
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   Pop-Location
   ```

---

## Estructura del repositorio

```text
├── AGENTS.md                   # Reglas de arquitectura, seguridad y flujo de trabajo
├── docs/setup-qemu-ovmf.md     # Guía de instalación de QEMU y OVMF por plataforma
├── src/                        # Frontend React + TypeScript + Vite
└── src-tauri/                  # Backend Rust (Tauri v2)
    └── src/
        ├── usb/                # Detección y filtrado seguro de USB por SO
        ├── firmware/           # Resolución de SeaBIOS / OVMF y NVRAM temporal
        ├── qemu/               # Constructor de argumentos y proceso QEMU
        └── commands.rs         # Comandos Tauri y streaming de logs
```
