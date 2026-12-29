<div align="center">

<img src="docs/banner.svg" alt="TUIverse : toutes vos applications terminal au même endroit" width="100%">

Trouvez, ouvrez, installez, mettez à jour et désinstallez les applications terminal de votre Linux.<br>Une seule fenêtre, au clavier ou à la souris.

[![Release](https://img.shields.io/github/v/release/Pierre747/tuiverse?style=flat-square&color=5eead4&labelColor=0a1418)](https://github.com/Pierre747/tuiverse/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Pierre747/tuiverse/ci.yml?branch=main&style=flat-square&label=tests&labelColor=0a1418)](https://github.com/Pierre747/tuiverse/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-c4b5fd?style=flat-square&labelColor=0a1418)](#documentation)

[English](README.md) · **Français** · [Español](README.es.md)

<img src="docs/demo.webp" alt="TUIverse s'ouvre, parcourt le catalogue, désinstalle une application puis la réinstalle" width="100%">

</div>

## Installer

| Votre système | Télécharger | Puis, dans le dossier du fichier |
|---|---|---|
| **Tout Linux** | [`.AppImage`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.AppImage) | `chmod +x tuiverse-x86_64.AppImage && ./tuiverse-x86_64.AppImage` |
| Arch, CachyOS, Manjaro | [`.pkg.tar.zst`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.pkg.tar.zst) | `sudo pacman -U ./tuiverse-x86_64.pkg.tar.zst` |
| Debian, Ubuntu, Mint | [`.deb`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.deb) | `sudo apt install ./tuiverse-x86_64.deb` |
| Fedora, AlmaLinux | [`.rpm`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.rpm) | `sudo dnf install ./tuiverse-x86_64.rpm` |
| openSUSE | [`.rpm`](https://github.com/Pierre747/tuiverse/releases/latest/download/tuiverse-x86_64.rpm) | `sudo zypper install --allow-unsigned-rpm ./tuiverse-x86_64.rpm` |

Sur ARM (Raspberry Pi 4 ou 5 avec un système 64 bits…), prenez les fichiers `aarch64` sur la [page de la version](https://github.com/Pierre747/tuiverse/releases/latest). Autres moyens : [guide d'installation](docs/guide/fr.md#installer).

Ensuite, TUIverse se met à jour lui-même : appuyez sur `v` dans l'onglet `Updates`. [Comment ça marche](docs/guide/fr.md#mettre-à-jour-tuiverse).

## Utiliser

Lancez `tuiverse`. Tout ce que vous pouvez faire est affiché ; ces touches suffisent :

| | |
|---|---|
| ↑ ↓ et ← → | Se déplacer, changer d'onglet |
| `/` | Chercher une application |
| Entrée | Ouvrir, ou installer |
| `u` · `d` | Mettre à jour · désinstaller |
| `?` · `q` | Aide · quitter |

## Vous gardez la main

- **Rien ne change sans votre accord.** La commande exacte s'affiche d'abord, et c'est votre gestionnaire de paquets qui l'exécute.
- **Jamais besoin de le lancer en root**, et il ne voit jamais votre mot de passe.
- **Un catalogue vivant.** Chaque semaine, nous cherchons de nouvelles applications terminal et vérifions que chaque projet est toujours actif. Les nouvelles applications arrivent sans nouvelle version de TUIverse, si vous acceptez un petit téléchargement par jour.
- **Aucune télémétrie.** Rien ne part en ligne sans votre demande.

Fonctionne avec pacman et l'AUR, APT, DNF, Flatpak, Homebrew, Cargo, npm, pipx, uv et Go. L'application est en anglais.

## Vous avez créé une application terminal ?

Faites-la découvrir à tous les utilisateurs de TUIverse. Un court formulaire, sans code à écrire : nous la vérifions, puis elle rejoint le catalogue.

[![Proposer mon application](https://img.shields.io/badge/Proposer%20mon%20application-5eead4?style=for-the-badge)](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml)

## Documentation

**[Guide complet](docs/guide/fr.md)** · [Changements](CHANGELOG.md) · [Contribuer](CONTRIBUTING.md)

Code sous licence [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE), catalogue sous CC0.
