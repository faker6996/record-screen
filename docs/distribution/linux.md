# Linux Guide

## Install

### APT Repository (Recommended)

```bash
KEY=/usr/share/keyrings/record-screen-archive-keyring.gpg
URL=https://faker6996.github.io/record-screen/apt

curl -fsSL "$URL/record-screen-archive-keyring.asc" \
  | sudo gpg --dearmor --yes -o "$KEY"

printf 'deb [signed-by=%s] %s stable main\n' "$KEY" "$URL" \
  | sudo tee /etc/apt/sources.list.d/record-screen.list >/dev/null

sudo apt update && sudo apt install -y record-screen
```

To update later:

```bash
sudo apt update && sudo apt upgrade -y
```

### Direct `.deb` package

You can also install a downloaded Debian package directly:

```bash
sudo apt install ./record-screen_<version>_amd64.deb
```

Install the native runtime packages first if they are not already available:

```bash
sudo apt update
sudo apt install \
  gstreamer1.0-tools \
  gstreamer1.0-plugins-base \
  gstreamer1.0-plugins-good \
  gstreamer1.0-plugins-bad \
  gstreamer1.0-plugins-ugly \
  gstreamer1.0-pipewire
```

## Requirements

- Debian or Ubuntu based distribution with `apt`
- X11 desktop session, or a Wayland session with XWayland compatibility
- `gst-launch-1.0` and the required GStreamer plugins on `PATH` (including an AAC encoder such as `voaacenc` from `gstreamer1.0-plugins-bad` or `avenc_aac` from `gstreamer1.0-libav` for audio capture)
- PulseAudio or PipeWire (`pactl` or `wpctl`) for microphone and system-audio loopback capture

## First run

Launch the app from the application menu or from the shell:

```bash
record-screen-desktop
```

Before recording:

- choose `Full desktop`, a specific display, a single window, or `Custom region` (drag-to-select across single or multi-monitor setups) in the launcher
- confirm the output folder is correct
- on X11: make sure `DISPLAY` is set
- on Wayland: the app can negotiate a native ScreenCast portal / PipeWire session, but pure Wayland recording still needs more runtime hardening before it matches the X11 lane

## Linux Runtime Status

- `X11`: supported for real recording through the native X11 GStreamer lane
- `Wayland + XWayland`: supported through the same native X11 GStreamer lane
- `Wayland-only`: native portal / PipeWire / GStreamer lane exists, but is not fully hardened yet

The current repo already includes:

- ScreenCast portal capability probing
- GStreamer PipeWire runtime probing
- native DBus lifecycle execution for:
  - `CreateSession`
  - `SelectSources`
  - `Start`
  - `OpenPipeWireRemote`
- parser and command-plan scaffolding for:
  - `CreateSession`
  - `SelectSources`
  - `Start`
  - `OpenPipeWireRemote`

Reference:

- [`docs/architecture/linux-wayland.md`](../architecture/linux-wayland.md)
  Includes the current implementation status plus the next-step checklist for continuing pure Wayland support on a Linux machine.

## Print key and login

The first launch asks two things:

- **Use Print for screenshots** (Xfce and GNOME). The app points the desktop's own Print shortcut at `record-screen-desktop --screenshot`, which works even while the app is closed. Undo it with **Shortcuts → Give Print back**. On other desktops, set that shortcut by hand.
- **Start when I log in.** Writes `~/.config/autostart/record-screen.desktop`, which starts the app in the tray with `--background`.

On GNOME with Wayland, the desktop also asks whether Record Screen may take screenshots, right after **Save**. Until you agree, Print keeps opening the desktop's own tool.

- **Ubuntu 24.04 and later** ask once: choose **Allow**. After **Deny**, screenshots fail until you allow them in the system settings, under **Apps → Record Screen**.
- **Ubuntu 22.04** (GNOME 42) shows a preview and asks for every screenshot: choose **Share**. GNOME 42 cannot remember the answer. Log in with **Ubuntu on Xorg** to avoid the question.

## Uninstall

Choose **Shortcuts → Give Print back** first. The package cannot undo per-user settings, so Print would do nothing afterwards.

```bash
sudo apt remove record-screen
```

## Notes on `apt`

The package is installable with `apt install ./file.deb` today.
The release workflow also includes a signed APT repository publish path; see:

- [`docs/distribution/apt-repo.md`](./apt-repo.md)
