<div align="center">

<img src="docs/banner.svg" alt="TUIverse: every terminal app, one beautiful place" width="100%">

Find, open, install, update and uninstall the terminal apps of your Linux machine.<br>One window, your keyboard or your mouse.

[![Release](https://img.shields.io/github/v/release/Pierre747/tuiverse?style=flat-square&color=5eead4&labelColor=0a1418)](https://github.com/Pierre747/tuiverse/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Pierre747/tuiverse/ci.yml?branch=main&style=flat-square&label=tests&labelColor=0a1418)](https://github.com/Pierre747/tuiverse/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-c4b5fd?style=flat-square&labelColor=0a1418)](#documentation)

**English** · [Français](README.fr.md) · [Español](README.es.md)

<img src="docs/demo.webp" alt="TUIverse opening, browsing the catalog, uninstalling an app and installing it again" width="100%">

</div>

## Install

| Your system | Download | Then, in the folder of the file |
|---|---|---|
| **Any Linux** | [`.AppImage`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.AppImage) | `chmod +x tuiverse-x86_64.AppImage && ./tuiverse-x86_64.AppImage` |
| Arch, CachyOS, Manjaro | [`.pkg.tar.zst`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.pkg.tar.zst) | `sudo pacman -U ./tuiverse-x86_64.pkg.tar.zst` |
| Debian, Ubuntu, Mint | [`.deb`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.deb) | `sudo apt install ./tuiverse-x86_64.deb` |
| Fedora, AlmaLinux | [`.rpm`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.rpm) | `sudo dnf install ./tuiverse-x86_64.rpm` |
| openSUSE | [`.rpm`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.rpm) | `sudo zypper install --allow-unsigned-rpm ./tuiverse-x86_64.rpm` |

On ARM (Raspberry Pi 4 or 5 with a 64-bit system…), take the `aarch64` files on the [release page](https://github.com/Pierre747/tuiverse/releases/latest). More ways: [install guide](docs/guide/en.md#install).

Later, TUIverse updates itself: press `v` in the tab `Updates`. [How it works](docs/guide/en.md#updating-tuiverse).

## Use

Run `tuiverse`. Everything you can do is on screen; these keys are enough:

| | |
|---|---|
| ↑ ↓ and ← → | Move, change tab |
| `/` | Search any app |
| Enter | Open, or install |
| `u` · `d` | Update · uninstall |
| `?` · `q` | Help · quit |

## You stay in charge

- **Nothing changes without your yes.** The exact command is shown first, and your own package manager runs it.
- **Never needs to run as root**, never sees your password.
- **A living catalog.** Every week, we look for new terminal apps and check that every project is still alive. New apps arrive without a new version of TUIverse, if you agree to a small download a day.
- **No telemetry.** Nothing goes online unless you ask.

Works with pacman and the AUR, APT, DNF, Flatpak, Homebrew, Cargo, npm, pipx, uv and Go.

## You made a terminal app?

Put it in front of every TUIverse user. Fill in a short form, no code to write: we check the app, then add it to the catalog.

[![Suggest your app](https://img.shields.io/badge/Suggest%20your%20app-5eead4?style=for-the-badge)](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml)

## Documentation

**[Complete guide](docs/guide/en.md)** · [Changes](CHANGELOG.md) · [Contribute](CONTRIBUTING.md)

Code under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), catalog under CC0.
