<div align="center">
  <h1>🎥 Record Screen</h1>
  <p>A fast, lightweight, and easy-to-use cross-platform screen recorder and screenshot tool.</p>

  <p>
    <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="Cross-Platform" />
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" alt="React 19" />
    <img src="https://img.shields.io/badge/Rust-1.85+-000000?logo=rust&logoColor=white" alt="Rust 1.85+" />
  </p>

  <img src="docs/assets/screenshot-demo.gif" width="820" alt="Taking a screenshot: press Print, drag to select a region, draw a red box and an arrow, add a note, blur an email address, then press Enter to copy" />
</div>

---

Welcome to **Record Screen**! Whether you want to record a quick tutorial, save an important meeting, or capture a bug, this app provides a seamless and high-performance recording experience directly from your desktop.

## ✨ Key Features

- 🎯 **Capture Anything:** Record your full desktop, a specific window, or drag to select a custom capture region.
- 📸 **Screenshots You Can Mark Up:** Press <kbd>Print</kbd>, drag a region, draw on it right there, then copy or save. Or record a video of that region.
- 🐞 **Bug Reports:** Turn a recording into a Markdown report for GitHub or Jira, with your system and display filled in. Nothing is uploaded.
- ✂️ **Trim and Share (Linux):** Cut the start and the end off without losing quality, or export an MP4 or GIF under 10 MB.
- 🔊 **Clear Audio:** Capture your microphone narrations, your system's internal audio, or mix both together effortlessly.
- ⌨️ **Keyboard-First:** Control your entire recording session using global keyboard shortcuts without needing to click around.
- ⚡ **High Performance:** Built with modern technologies (Rust) to ensure smooth recording without draining your system resources.
- 🌍 **Cross-Platform:** Works beautifully everywhere you do—macOS, Windows, and Linux.

---

## 🎥 Record Your Screen

<div align="center">
  <img src="docs/assets/recording-demo.gif" width="820" alt="Recording the desktop: click Start recording, hide the launcher, stop from the floating HUD, then find the video under Recent" />
</div>

1. **Launch the App:** Open "Record Screen". A sleek, minimal launcher will appear on your screen.
2. **Select your Target:** Choose whether you want to record the **Full desktop**, a specific **Window**, or a **Custom region**.
3. **Configure Audio:** Toggle your **Microphone** or **System Audio** on or off based on your needs.
4. **Start Recording:** Press `Ctrl/Cmd + Shift + R` or click the Start recording button on the launcher.
5. **Stop Recording:** Press `Ctrl/Cmd + Shift + R` again. Your video will be saved automatically!

---

## 🐞 Report a Bug

1. **Record the bug,** then open the video under **Recent**.
2. **Cut it short** (Linux): drag the two ends of the bar, then click **Save trimmed copy**. The copy keeps full quality, so it starts at the closest point that allows this, up to about a second earlier. The original never changes.
3. **Make it small** (Linux): choose **MP4** or **GIF**, then click **Export under 10 MB**. This works on the part you selected. A GIF has no sound. If text would get too hard to read, the app says so and suggests a shorter length.
4. **Click Bug report,** fill in what you know and copy the report. It is Markdown, ready to paste into GitHub or Jira. Attach the video there yourself.

The report contains your operating system, displays, what was recorded and the app version. It never adds your user name, computer name, file paths or window titles. Videos from before this feature have no such details, so those fields start empty. A draft is kept until you quit the app.

---

## 📸 Take a Screenshot

1. **Press <kbd>Print</kbd>** (Windows: <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>2</kbd>, macOS: <kbd>Cmd</kbd> + <kbd>Shift</kbd> + <kbd>2</kbd>), or use **Take Screenshot** in the launcher or tray. The screen freezes.
2. **Drag to select a region.** Drag its edges to adjust it.
3. **Mark it up** with the toolbar or the keys below.
4. **Finish:**

| Key | Result |
| :--- | :--- |
| <kbd>Enter</kbd> or <kbd>Ctrl/Cmd</kbd> + <kbd>C</kbd> | Copy to the clipboard |
| <kbd>Ctrl/Cmd</kbd> + <kbd>S</kbd> | Save to `~/Pictures/Record Screen` |
| <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> | Choose where to save |
| <kbd>Esc</kbd> | Close without saving (while typing: cancel the text first) |

**Want a video instead?** Click **Record** in the same toolbar, or press <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd>. The two buttons next to it choose the sound: microphone and system audio. Press <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> again to stop. (Not on Wayland yet.)

<details>
<summary><b>Drawing tools and their keys</b></summary>

| Tool | Key | Tool | Key |
| :--- | :--- | :--- | :--- |
| Rectangle | <kbd>R</kbd> | Highlighter | <kbd>H</kbd> |
| Ellipse | <kbd>O</kbd> | Text | <kbd>T</kbd> |
| Arrow | <kbd>A</kbd> | Numbered step | <kbd>N</kbd> |
| Line | <kbd>L</kbd> | Blur | <kbd>B</kbd> |
| Pen | <kbd>P</kbd> | Select / move | <kbd>V</kbd> |

Hold <kbd>Shift</kbd> for squares, circles, and 45° lines. Undo with <kbd>Ctrl/Cmd</kbd> + <kbd>Z</kbd>. For passwords, crop them out instead of blurring.

</details>

> **Linux:** most desktops use <kbd>Print</kbd> for their own tool. On Xfce and GNOME, Record Screen offers to take the key over the first time you open it. On other desktops, set that system shortcut to run `record-screen-desktop --screenshot`.

---

## ⌨️ Global Shortcuts

You can control the app from anywhere on your computer using these default shortcuts. You can also customize them directly in the app settings! The app starts with your computer and waits in the system tray so they always work; turn that off in **Settings**.

| Action | Shortcut |
| :--- | :--- |
| 🔴 **Start / Stop Recording** | <kbd>Cmd/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> |
| ⏸️ **Pause / Resume** | <kbd>Cmd/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> |
| 🚀 **Show/Hide Launcher** | <kbd>Cmd/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>L</kbd> |
| 📸 **Take Screenshot** | <kbd>Print</kbd> (Windows/macOS: <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>2</kbd>) |
| 🎙️ **Mute / Unmute Mic** (before recording) | <kbd>Cmd/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> |

---

## 🔐 Important Permissions

Depending on your operating system, the app needs permission to capture your screen and audio.

- **macOS:** When you first run the app, you will be prompted to allow **Screen Recording** and **Microphone** access in System Settings. Just follow the on-screen instructions.
- **Windows / Linux:** Generally works out of the box! On some modern Linux setups (like Wayland), your system will ask you to confirm screen sharing when you start a recording.

Once a day, when you open the app, it asks GitHub whether there is a newer version and shows a button if so. Turn this off under **Settings → Check for updates**.

---

## 📥 Installation

You can install **Record Screen** using your OS package manager (recommended for easy updates) or download installers directly from the [GitHub Releases](https://github.com/faker6996/record-screen/releases/latest) page.

### 🐧 Linux (Ubuntu / Debian) — APT Repository (Recommended)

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

Or download the `.deb` package from [Releases](https://github.com/faker6996/record-screen/releases/latest) and run `sudo apt install ./record-screen_*_amd64.deb`. See [docs/distribution/linux.md](docs/distribution/linux.md) for details.

### 🍏 macOS — Homebrew (Recommended)

```bash
brew tap faker6996/tap
brew install --cask faker6996/tap/record-screen
```

To update later:

```bash
brew upgrade --cask record-screen
```

Or download the `.dmg` file from [Releases](https://github.com/faker6996/record-screen/releases/latest), open it, and drag **Record Screen** into your **Applications** folder. See [docs/distribution/macos.md](docs/distribution/macos.md) for details.

### 🪟 Windows

Download the latest `*-setup.exe` installer from [Releases](https://github.com/faker6996/record-screen/releases/latest) and run it. See [docs/distribution/windows.md](docs/distribution/windows.md) for details.

---

## 🛠️ For Developers

Are you a developer looking to contribute or understand how Record Screen works under the hood? All technical documentation, architecture overviews, and build instructions have been moved to the documentation folder.

- 🏗 **Architecture Overview:** [docs/architecture/overview.md](docs/architecture/overview.md)
- 🚀 **Build locally:** 
  ```bash
  npm install
  npm run dev
  ```
- 📚 **More Docs:** Check the [`docs/`](docs/) directory for detailed backend implementations, native backend plans, and Linux/Wayland compatibility tracking.
