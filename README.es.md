<div align="center">

<img src="docs/banner.svg" alt="TUIverse: todas tus aplicaciones de terminal en un solo lugar" width="100%">

Encuentra, abre, instala, actualiza y desinstala las aplicaciones de terminal de tu Linux.<br>Una sola ventana, con el teclado o el ratón.

[![Release](https://img.shields.io/github/v/release/Pierre747/tuiverse?style=flat-square&color=5eead4&labelColor=0a1418)](https://github.com/Pierre747/tuiverse/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Pierre747/tuiverse/ci.yml?branch=main&style=flat-square&label=tests&labelColor=0a1418)](https://github.com/Pierre747/tuiverse/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-c4b5fd?style=flat-square&labelColor=0a1418)](#documentación)

[English](README.md) · [Français](README.fr.md) · **Español**

<img src="docs/demo.webp" alt="TUIverse se abre, recorre el catálogo, desinstala una aplicación y la vuelve a instalar" width="100%">

</div>

## Instalar

| Tu sistema | Descargar | Después, en la carpeta del archivo |
|---|---|---|
| **Cualquier Linux** | [`.AppImage`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.AppImage) | `chmod +x tuiverse-x86_64.AppImage && ./tuiverse-x86_64.AppImage` |
| Arch, CachyOS, Manjaro | [`.pkg.tar.zst`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.pkg.tar.zst) | `sudo pacman -U ./tuiverse-x86_64.pkg.tar.zst` |
| Debian, Ubuntu, Mint | [`.deb`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.deb) | `sudo apt install ./tuiverse-x86_64.deb` |
| Fedora, AlmaLinux | [`.rpm`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.rpm) | `sudo dnf install ./tuiverse-x86_64.rpm` |
| openSUSE | [`.rpm`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.rpm) | `sudo zypper install --allow-unsigned-rpm ./tuiverse-x86_64.rpm` |

En ARM (Raspberry Pi 4 o 5 con un sistema de 64 bits…), usa los archivos `aarch64` de la [página de la versión](https://github.com/Pierre747/tuiverse/releases/latest). Otras formas: [guía de instalación](docs/guide/es.md#instalar).

Después, TUIverse se actualiza solo cuando se lo pides: pulsa `v` en la pestaña `Updates`. [Cómo funciona](docs/guide/es.md#actualizar-tuiverse).

## Usar

Ejecuta `tuiverse`. Todo lo que puedes hacer está en pantalla; bastan estas teclas:

| | |
|---|---|
| ↑ ↓ y ← → | Moverse, cambiar de pestaña |
| `/` | Buscar una aplicación |
| Intro | Abrir o instalar |
| `u` · `d` | Actualizar · desinstalar |
| `?` · `q` | Ayuda · salir |

## Tú tienes el control

- **Nada cambia sin tu permiso.** Primero se muestra el comando exacto, y lo ejecuta tu propio gestor de paquetes.
- **Nunca hace falta ejecutarlo como root**, y nunca ve tu contraseña.
- **Un catálogo vivo.** Cada semana buscamos nuevas aplicaciones de terminal y comprobamos que cada proyecto sigue activo. Las aplicaciones nuevas llegan sin una versión nueva de TUIverse, si aceptas una pequeña descarga al día.
- **Sin telemetría.** Nada sale a internet si no lo pides.

Funciona con pacman y el AUR, APT, DNF, Flatpak, Homebrew, Cargo, npm, pipx, uv y Go. La aplicación está en inglés.

## ¿Has creado una aplicación de terminal?

Dala a conocer a todos los usuarios de TUIverse. Un formulario corto, sin escribir código: la comprobamos y luego se une al catálogo.

[![Proponer mi aplicación](https://img.shields.io/badge/Proponer%20mi%20aplicaci%C3%B3n-5eead4?style=for-the-badge)](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml)

## Documentación

**[Guía completa](docs/guide/es.md)** · [Cambios](CHANGELOG.md) · [Contribuir](CONTRIBUTING.md)

Código con licencia [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), catálogo con CC0.
