# Ventoy BIOS/UEFI Emulator

Aplicación de escritorio multiplataforma para **Windows 11 (prioritario)**, **Linux** y **macOS** que emula el arranque **BIOS Legacy** y **UEFI** de un PC real mediante **QEMU**, diseñada para probar memorias USB booteables creadas con **Ventoy** sin riesgo de alterar o corromper la unidad física.

---

## Características principales

- **Modos de arranque:**
  - **BIOS Legacy:** SeaBIOS integrado en QEMU.
  - **UEFI y UEFI + Secure Boot:** Firmware OVMF / EDK2 (`edk2-x86_64-code.fd`, `edk2-x86_64-secure-code.fd`, `OVMF_CODE*.fd`) con copia temporal de `OVMF_VARS` por sesión cuando está disponible.
- **Seguridad e integridad de discos:**
  - Filtra exclusivamente unidades **USB extraíbles** verificadas a nivel de sistema operativo (`Get-Disk` en Windows, `lsblk` en Linux, `diskutil` en macOS), bloqueando discos del sistema e internos.
  - Re-valida el dispositivo justo antes de lanzar QEMU (`verify_usb_device_before_boot`).
  - Ejecuta QEMU con `-snapshot` por defecto, redirigiendo cualquier escritura a un archivo temporal sin escribir jamás en el USB físico.
- **Aceleración por hardware con fallback automático:**
  - Usa `whpx` (Windows 11), `kvm` (Linux) o `hvf` (macOS) cuando están disponibles en QEMU, con fallback automático a `tcg,thread=multi`.
- **Inspección y diagnóstico en tiempo real:**
  - Previsualización del comando `qemu-system-x86_64` generado y consola de logs (`stdout`/`stderr`/`system`) en vivo.

---

## Arquitectura del Proyecto

```mermaid
flowchart LR
    subgraph Frontend["Frontend (React + TypeScript + Vite)"]
        UI["App.tsx (UI y Consola)"]
        API["api/tauri.ts (invoke / listen)"]
        UI --> API
    end

    subgraph Tauri["Backend Rust (Tauri v2)"]
        CMD["commands.rs (Comandos y Estado)"]
        USB["usb/* (Detección y Filtro Seguro)"]
        FW["firmware/mod.rs (SeaBIOS / OVMF)"]
        QEMU["qemu/mod.rs (Builder y Subproceso)"]
        CMD --> USB
        CMD --> FW
        CMD --> QEMU
    end

    subgraph Host["Sistema Operativo y QEMU"]
        OS["SO: Get-Disk / lsblk / diskutil"]
        BIN["qemu-system-x86_64 (-snapshot)"]
        USB --> OS
        QEMU --> BIN
    end

    API <-->|"IPC Tauri (Comandos y Eventos)"| CMD
```

### Responsabilidades por módulo

| Capa | Archivo | Responsabilidad |
| :--- | :--- | :--- |
| **Frontend** | `src/App.tsx`, `src/api/tauri.ts`, `src/types/emulator.ts` | Interfaz gráfica, selector de USB, configuración de firmware/aceleración/RAM/CPU, previsualización y consola de eventos `qemu-log` / `qemu-exit`. |
| **Comandos Tauri** | `src-tauri/src/commands.rs`, `src-tauri/src/models.rs`, `src-tauri/src/error.rs` | Exposición de comandos (`check_environment`, `list_usb_drives`, `preview_qemu_command`, `start_emulation`, `stop_emulation`), estado del subproceso y streaming de logs. |
| **Detección USB** | `src-tauri/src/usb/{mod,windows,linux,macos}.rs` | Filtrado estricto de discos (`BusType == USB`, extraíble, no sistema/arranque) y validación de ruta física por SO. |
| **Firmware** | `src-tauri/src/firmware/mod.rs` | Detección de pares `OVMF_CODE` / `OVMF_VARS` (estándar y Secure Boot) y gestión de copia temporal por sesión. |
| **Motor QEMU** | `src-tauri/src/qemu/mod.rs` | Descubrimiento del binario QEMU, consulta de aceleradores (`-accel help`), fallback a `tcg`, construcción de flags con `-snapshot` y lanzamiento del proceso. |

---

## Flujo de Funcionamiento (Arranque Seguro)

```mermaid
sequenceDiagram
    actor U as Usuario
    participant UI as "Frontend (App.tsx)"
    participant CMD as "Backend (commands.rs)"
    participant USB as "Módulo USB"
    participant FW as "Módulo Firmware"
    participant Q as "qemu-system-x86_64"

    U->>UI: Pulsa "Iniciar Emulación"
    UI->>CMD: invoke("start_emulation", config)
    CMD->>USB: verify_usb_device_before_boot(devicePath)
    USB-->>CMD: OK (USB extraíble verificado)
    CMD->>FW: resolve_firmware(firmware)
    FW-->>CMD: Ruta OVMF_CODE + copia temporal OVMF_VARS
    CMD->>Q: spawn_qemu(["-machine", "q35", "-accel", ..., "-snapshot", ...])
    Q-->>CMD: stdout / stderr en tiempo real
    CMD-->>UI: Eventos "qemu-log"
    U->>UI: Pulsa "Detener" (o cierra ventana QEMU)
    UI->>CMD: invoke("stop_emulation")
    CMD->>Q: kill() + wait()
    CMD->>FW: cleanup_temp_vars()
    CMD-->>UI: Evento "qemu-exit"
```

---

## Guía de Uso y Casos de Uso

### Requisitos previos

1. **QEMU (`qemu-system-x86_64`)** y firmware **OVMF / EDK2** instalados en el sistema. Consulta [docs/setup-qemu-ovmf.md](docs/setup-qemu-ovmf.md).
2. En **Windows 11**, ejecutar la aplicación (o la terminal con `pnpm tauri dev`) como **Administrador** para que QEMU pueda leer `\\.\PhysicalDriveN` en modo `-snapshot`.

### Caso de uso 1: Verificar el entorno antes de probar

1. Abre la aplicación y revisa la tarjeta **Estado del Entorno**:
   - **QEMU:** Debe mostrar la versión detectada (ej. `QEMU emulator version 11.2.0`).
   - **OVMF (UEFI):** Debe indicar `Disponible` si vas a probar arranque UEFI o Secure Boot.
   - **Privilegios elevados:** Debe indicar `Sí` en Windows 11 para acceder al USB físico.
   - **Aceleradores:** Muestra los aceleradores soportados por tu binario QEMU (ej. `tcg, whpx`).

### Caso de uso 2: Probar el menú de Ventoy en BIOS Legacy

1. Conecta tu memoria USB preparada con Ventoy y pulsa **Actualizar** en **Unidad USB (Ventoy)**.
2. Selecciona tu unidad (por ejemplo, `Flash Disk 3.0 (\\.\PhysicalDrive3)`).
3. En **Configuración de Arranque**, elige:
   - **Firmware:** `BIOS Legacy (SeaBIOS)`
   - **Aceleración:** `Automática (fallback TCG)`
   - **RAM (MB):** `2048` (o `4096` si vas a arrancar ISOs pesadas)
   - **Núcleos CPU:** `2`
4. Pulsa **Iniciar Emulación**. Se abrirá la ventana de QEMU mostrando el menú de Ventoy en modo BIOS sin escribir nada en el USB físico.

### Caso de uso 3: Validar arranque UEFI y Secure Boot

1. Con la misma unidad USB seleccionada, cambia **Firmware** a `UEFI (OVMF)` o `UEFI + Secure Boot`.
2. Pulsa **Previsualizar Comando** si quieres inspeccionar los flags exactos (incluyendo `-snapshot` y el `pflash` de OVMF) antes de lanzar la máquina virtual.
3. Pulsa **Iniciar Emulación** y verifica que Ventoy cargue en modo UEFI y arranque las ISOs seleccionadas.
4. Al terminar, cierra la ventana de QEMU o pulsa **Detener**.

### Caso de uso 4: Diagnóstico de errores mediante la Consola de Logs

- Si QEMU falla al iniciar (por ejemplo, por falta de privilegios UAC o un acelerador no disponible en el host), la tarjeta **Consola de Logs** muestra en tiempo real la línea exacta de `[system]` y `[stderr]` para diagnosticar el problema al instante.

---

## Desarrollo y Pruebas

1. Instalar dependencias del frontend:
   ```bash
   pnpm install
   ```
2. Ejecutar en modo desarrollo:
   ```bash
   pnpm tauri dev
   ```
3. Validaciones de calidad (frontend y backend):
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
