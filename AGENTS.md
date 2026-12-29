# AGENTS.md — Emulador de Arranque BIOS/UEFI para Ventoy USB

Este documento define la arquitectura, reglas de seguridad, convenciones de código y directrices de trabajo para cualquier agente o desarrollador que colabore en este repositorio.

---

## 1. Visión General del Proyecto

Aplicación de escritorio multiplataforma para **Windows 11 (prioritario)**, **Linux** y **macOS**, cuyo objetivo es emular el arranque BIOS Legacy y UEFI de un PC real para probar memorias USB booteables creadas con **Ventoy** (permitiendo validar tanto el menú de Ventoy como el arranque completo de las ISOs contenidas en la unidad).

---

## 2. Stack Tecnológico y Arquitectura

- **Framework Desktop:** Tauri v2
  - **Backend / Core (`src-tauri/`):** Rust. Encargado de la detección segura de unidades USB físicas, validación de privilegios, construcción de comandos de emulación, gestión del ciclo de vida del proceso QEMU y captura de logs/errores.
  - **Frontend (`src/`):** TypeScript + React + Vite. Encargado de la interfaz gráfica (selector de USB, configuración de firmware/hardware emulado, consola de estado y controles de ejecución).
- **Motor de Emulación:** **QEMU** (`qemu-system-x86_64`) gestionado como subproceso controlado.
  - **BIOS Legacy:** SeaBIOS (integrado en QEMU).
  - **UEFI (con y sin Secure Boot):** Firmware OVMF / EDK2 (`OVMF_CODE`, `OVMF_VARS`, variantes `secboot`).
  - **Aceleración por Hardware (con fallback automático a `tcg`):**
    - **Windows 11:** WHPX (`-accel whpx`, fallback `-accel tcg`).
    - **Linux:** KVM (`-accel kvm`, fallback `-accel tcg`).
    - **macOS:** HVF (`-accel hvf`, fallback `-accel tcg`; considerar compatibilidad x86_64 en Apple Silicon).

---

## 3. Reglas Críticas de Seguridad e Integridad de Discos (NO NEGOCIABLE)

El acceso a discos físicos conlleva riesgo de pérdida de datos si se maneja mal. Todo agente debe respetar estrictamente estas reglas:

1. **Bloqueo absoluto de discos del sistema e internos:**
   - Jamás se debe listar como seleccionable, ni pasar a QEMU, el disco del sistema operativo, discos internos fijos (NVMe, SATA internos) ni particiones individuales del host.
   - Solo se permiten unidades **extraíbles por bus USB** verificadas a nivel de sistema operativo.
2. **Modo Snapshot / Solo lectura en USB por defecto:**
   - QEMU debe lanzarse por defecto con `-snapshot` (redirigiendo todas las escrituras a un archivo temporal en caché/disco del sistema, sin escribir jamás en el USB físico).
   - Esto permite que Ventoy e ISOs Live funcionen con normalidad sin riesgo de corromper la memoria USB.
   - Cualquier opción futura de lectura/escritura directa debe estar desactivada por defecto y requerir confirmación explícita del usuario.
3. **Validación previa al arranque:**
   - Antes de invocar `qemu-system-x86_64`, el backend en Rust debe re-verificar que el identificador de dispositivo (`\\.\PhysicalDriveN`, `/dev/sdX`, `/dev/diskN`) sigue correspondiendo a una unidad USB extraíble válida.
4. **Prohibición de operaciones destructivas:**
   - Prohibido ejecutar o automatizar herramientas de formateo, particionado o escritura cruda (`diskpart`, `format`, `dd`, `mkfs`, etc.) sobre unidades físicas.
5. **Pruebas seguras:**
   - Los tests automatizados **nunca** deben interactuar con discos físicos reales. Usar archivos de imagen virtuales (`.img` / `.qcow2`) creados en directorios temporales de prueba y mocks para las respuestas del SO.

---

## 4. Consideraciones por Sistema Operativo

- **Windows 11 (Plataforma Principal):**
  - El acceso directo a `\\.\PhysicalDriveN` requiere privilegios de Administrador (UAC).
  - La detección de unidades USB debe usar APIs nativas de Windows / WMI / `IOCTL_STORAGE_QUERY_PROPERTY` para confirmar `BusType == USB` y propiedad extraíble, excluyendo discos del sistema.
  - Gestionar adecuadamente el bloqueo de volúmenes montados si Windows impide la lectura cruda por QEMU.
- **Linux:**
  - Detección mediante `lsblk -J` y `/sys/block/` verificando `TRAN=usb` y `RM=1`.
  - Acceso a `/dev/sdX` mediante permisos de grupo (`disk`) o elevación controlada (`pkexec` / Polkit).
- **macOS:**
  - Detección mediante `diskutil list -plist` filtrando `External` / `Removable` y protocolo USB.
  - Puede requerir elevación (`sudo` / Authorization Services) y `diskutil unmountDisk` previo para permitir el acceso de QEMU a `/dev/diskN` o `/dev/rdiskN`.

---

## 5. Estructura Esperada del Repositorio

```text
/
├── AGENTS.md               # Este archivo de reglas y arquitectura
├── src/                    # Frontend (React + TypeScript + Vite)
│   ├── components/         # Componentes de UI reutilizables
│   ├── hooks/              # Hooks de estado y comunicación con Tauri
│   └── types/              # Tipos compartidos con el backend
├── src-tauri/              # Backend Rust (Tauri v2)
│   ├── src/
│   │   ├── usb/            # Detección y filtrado seguro de USB por SO
│   │   ├── qemu/           # Construcción de argumentos y gestor de procesos QEMU
│   │   ├── firmware/       # Gestión de SeaBIOS y OVMF (UEFI / Secure Boot)
│   │   └── commands.rs     # Comandos expuestos al frontend vía Tauri
│   └── Cargo.toml
└── docs/                   # Documentación técnica y guías de uso
```

---

## 6. Estándares de Código y Calidad

- **Rust (`src-tauri/`):**
  - Formateo obligatorio con `cargo fmt` y linting sin advertencias con `cargo clippy -- -D warnings`.
  - Manejo de errores explícito y tipado (ej. `thiserror`), serializable hacia el frontend.
  - **Prohibido** usar `.unwrap()` o `.expect()` en rutas de ejecución relacionadas con discos, procesos externos o I/O de usuario.
  - Separar la lógica pura (ej. construcción de flags de QEMU, parseo de metadata de discos) de las llamadas al sistema para facilitar pruebas unitarias.
- **TypeScript / React (`src/`):**
  - `strict: true` en `tsconfig.json`. Prohibido usar `any` sin justificación.
  - Toda comunicación con Rust debe pasar por wrappers tipados sobre `invoke()`.
- **Control de versiones y archivos:**
  - No commitear binarios pesados de QEMU ni imágenes ISO/IMG en Git. Documentar cómo obtener o empaquetar QEMU y OVMF en `docs/` o scripts de setup.
  - **Commits granulares:** Registrar los cambios en commits pequeños y enfocados, con un máximo de **3 a 5 archivos por commit** y responsabilidades claramente delimitadas.

---

## 7. Directrices de Trabajo para Agentes

1. **Verificar antes de asumir:** Inspeccionar los archivos existentes y versiones de herramientas (`rustc`, `cargo`, `node`, `qemu-system-x86_64`) antes de implementar.
2. **Cambios incrementales y verificables:** Implementar por fases claras (ej. 1. Scaffolding Tauri, 2. Detección USB segura, 3. Constructor y runner QEMU, 4. UI, 5. Empaquetado/OVMF).
3. **Validar tras cada cambio:** Ejecutar `cargo test`, `cargo clippy`, y `npm run build` / `tsc --noEmit` según corresponda antes de dar una tarea por terminada.
4. **Actualizar `AGENTS.md`:** Si se modifica la estructura principal, dependencias clave o reglas de seguridad, actualizar este documento en el mismo cambio.
