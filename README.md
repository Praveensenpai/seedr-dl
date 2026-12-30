<div align="center">

# seedr-dl

**Fast Seedr.cc downloader that pulls cached torrents in parallel and organizes media for Jellyfin.**

[![Download Latest](https://img.shields.io/badge/Download-Latest_Release-89b4fa?style=for-the-badge&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/seedr-dl/releases/latest)
[![Quick Start](https://img.shields.io/badge/Quick_Start-Install-a6e3a1?style=for-the-badge&logo=linux&logoColor=1e1e2e)](#quick-start)
[![Usage](https://img.shields.io/badge/Usage-Commands-cba6f7?style=for-the-badge&logo=gnubash&logoColor=1e1e2e)](#usage)
[![Report Issue](https://img.shields.io/badge/Support-Issues-f38ba8?style=for-the-badge&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/seedr-dl/issues)

![Release](https://img.shields.io/github/v/release/Praveensenpai/seedr-dl?style=flat-square&color=cba6f7)
![Platform](https://img.shields.io/badge/Platform-Linux-FCC624?style=flat-square&logo=linux&logoColor=black)
![License](https://img.shields.io/badge/License-MIT-89b4fa?style=flat-square)

</div>

---

## <img src="https://api.iconify.design/lucide/monitor.svg?color=%23cba6f7" width="18" height="18" align="absmiddle" /> Showcase

<div align="center">
  <img src="assets/showcase.png" alt="seedr-dl showcase" width="820" />
</div>

---

## <img src="https://api.iconify.design/lucide/sparkles.svg?color=%23cba6f7" width="18" height="18" align="absmiddle" /> Features

| | Feature | What it does |
| :---: | :--- | :--- |
| <img src="https://api.iconify.design/lucide/zap.svg?color=%23f9e2af" width="16" height="16" /> | **Parallel Downloads** | Pulls files from Seedr using multiple streams for faster speeds. |
| <img src="https://api.iconify.design/lucide/folder-check.svg?color=%23a6e3a1" width="16" height="16" /> | **Auto Organizing** | Renames and sorts movies and shows into clean Jellyfin folders. |
| <img src="https://api.iconify.design/lucide/bell.svg?color=%23cba6f7" width="16" height="16" /> | **Live Progress Events** | Emits `--json` updates or posts progress webhooks to other tools. |
| <img src="https://api.iconify.design/lucide/trash-2.svg?color=%2389b4fa" width="16" height="16" /> | **Easy Cloud Cleanup** | List, cancel, or clear finished folders from Seedr in one command. |

---

## <img src="https://api.iconify.design/lucide/download.svg?color=%2389b4fa" width="18" height="18" align="absmiddle" /> Quick Start

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/seedr-dl/main/install.sh | bash
```

Update anytime:

```bash
seedr-dl update
```

<details>
<summary>Build from source</summary>

```bash
git clone https://github.com/Praveensenpai/seedr-dl.git
cd seedr-dl && cargo build --release
install -Dm 755 target/release/seedr-dl ~/.local/bin/seedr-dl
```

</details>

---

## <img src="https://api.iconify.design/lucide/terminal.svg?color=%23a6e3a1" width="18" height="18" align="absmiddle" /> Usage

```bash
seedr-dl auth                              # Sign in to Seedr
seedr-dl download "magnet:?xt=urn:btih:..."# Download and organize a torrent
seedr-dl list                              # List cloud items
seedr-dl clean                             # Remove completed cloud folders
seedr-dl config --show                     # View current settings
```

Also works as a Rust library (`seedr_dl::download_magnet`) for custom apps.

---

## License

MIT License · [Praveensenpai](https://github.com/Praveensenpai)
