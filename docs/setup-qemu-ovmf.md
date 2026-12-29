# Guía de Instalación de QEMU y OVMF

Este proyecto utiliza **QEMU (`qemu-system-x86_64`)** y firmware **OVMF / EDK2** instalado en el sistema del usuario (no se versionan binarios pesados en Git).

## Windows 11 (Prioritario)

1. Descarga e instala QEMU para Windows desde el instalador oficial (`qemu-w64-setup-*.exe`) o mediante `winget`:
   ```powershell
   winget install SoftwareFreedomConservancy.QEMU
   ```
2. Asegúrate de que `C:\Program Files\qemu` esté en el `PATH` (la aplicación también busca automáticamente en esa ruta).
3. El instalador oficial incluye los archivos EDK2/OVMF en `C:\Program Files\qemu\share\` (`edk2-x86_64-code.fd`, `edk2-x86_64-secure-code.fd`, `edk2-i386-vars.fd`).
4. **Privilegios:** Para acceder a `\\.\PhysicalDriveN` en modo lectura cruda con `-snapshot`, ejecuta la aplicación como **Administrador**.
5. **Aceleración (opcional):** Habilita **Windows Hypervisor Platform (WHPX)** en *Activar o desactivar características de Windows* para usar `-accel whpx`. Si no está activo, la aplicación usará `-accel tcg` automáticamente.

## Linux

1. Instala QEMU y OVMF según tu distribución:
   - **Debian / Ubuntu:** `sudo apt install qemu-system-x86 ovmf`
   - **Fedora:** `sudo dnf install qemu-system-x86 edk2-ovmf`
   - **Arch Linux:** `sudo pacman -S qemu-full edk2-ovmf`
2. Para acceso sin `root` a `/dev/sdX`, añade tu usuario al grupo `disk` (con precaución) o ejecuta con elevación controlada.

## macOS

1. Instala QEMU mediante Homebrew (incluye archivos EDK2/OVMF en `share/qemu/`):
   ```bash
   brew install qemu
   ```
2. Si la unidad USB está montada por macOS y bloquea el acceso de QEMU, desmóntala antes de iniciar (sin expulsarla):
   ```bash
   diskutil unmountDisk /dev/diskN
   ```
