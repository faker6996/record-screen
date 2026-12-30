<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="96" alt="" />
  <h1>Record Screen</h1>
  <p>Record your screen, mark up screenshots and write bug reports.<br />Free and open source, for Linux, macOS and Windows.</p>

  <p>
    <a href="https://github.com/faker6996/record-screen/releases/latest"><img src="https://img.shields.io/github/v/release/faker6996/record-screen?label=release&color=DA2C32" alt="Latest release" /></a>
    <img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-555" alt="Linux, macOS and Windows" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-555" alt="MIT license" /></a>
  </p>

  <p>
    <a href="#install">Install</a> ·
    <a href="#record-your-screen">Record</a> ·
    <a href="#take-a-screenshot">Screenshot</a> ·
    <a href="#report-a-bug">Bug report</a> ·
    <a href="#shortcuts">Shortcuts</a> ·
    <a href="#development">Development</a>
  </p>

  <img src="docs/assets/screenshot-demo.gif" width="820" alt="Taking a screenshot: press Print, drag to select a region, draw a red box and an arrow, add a note, blur an email address, then press Enter to copy" />
</div>

## Features

- **Record anything.** The full desktop, one window, or a region you drag.
- **Mark up screenshots in place.** Press <kbd>Print</kbd>, drag a region, draw on it, then copy or save.
- **Write bug reports.** Turn a recording into a Markdown report for GitHub or Jira, with your system and display filled in. Nothing is uploaded.
- **Trim and share (Linux).** Cut the start and end without losing quality, or export an MP4 or GIF under 10 MB.
- **Choose the sound.** Record your microphone, the system audio, or both. On Windows, recording both may fail if the two devices use different audio formats.
- **Work from the keyboard.** Global shortcuts start, pause and stop a recording from any app.

## Install

### Linux (Ubuntu, Debian)

Add the APT repository, so that updates arrive with the rest of your system:

```bash
KEY=/usr/share/keyrings/record-screen-archive-keyring.gpg
URL=https://faker6996.github.io/record-screen/apt

curl -fsSL "$URL/record-screen-archive-keyring.asc" \
  | sudo gpg --dearmor --yes -o "$KEY"

printf 'deb [signed-by=%s] %s stable main\n' "$KEY" "$URL" \
  | sudo tee /etc/apt/sources.list.d/record-screen.list >/dev/null

sudo apt update && sudo apt install -y record-screen
```

### macOS

```bash
brew tap faker6996/tap
brew install --cask faker6996/tap/record-screen
```

### Windows

Download the `*-setup.exe` installer from the [latest release](https://github.com/faker6996/record-screen/releases/latest) and run it.

<details>
<summary><b>Update, or install from a file</b></summary>

| System | Update | Install from a [release](https://github.com/faker6996/record-screen/releases/latest) file | More |
| :--- | :--- | :--- | :--- |
| Linux | `sudo apt update && sudo apt install record-screen` | Download the `.deb`, then run `sudo apt install ./Record.Screen_*_amd64.deb` | [Linux guide](docs/distribution/linux.md) |
| macOS | `brew upgrade --cask record-screen` | Open the `.dmg` and drag **Record Screen** into **Applications** | [macOS guide](docs/distribution/macos.md) |
| Windows | Run the newer installer | Run the `*-setup.exe` installer | [Windows guide](docs/distribution/windows.md) |

</details>

## Record your screen

<div align="center">
  <img src="docs/assets/recording-demo.gif" width="820" alt="Recording the desktop: click Start recording, hide the launcher, stop from the floating HUD, then find the video under Recent" />
</div>

1. Open **Record Screen** and choose **Desktop**, **Window** or **Region**.
2. Turn **Microphone** and **System audio** on or off.
3. Click **Start recording**, or press <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd>.
4. Press the same keys to stop. The video is saved and listed under **Recent**.

## Take a screenshot

1. Press <kbd>Print</kbd>, or <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>2</kbd> on Windows and macOS. The screen freezes.
2. Drag to select a region. Drag its edges to adjust it.
3. Draw on it with the toolbar or the keys below.
4. Finish with one of these:

| Key | Result |
| :--- | :--- |
| <kbd>Enter</kbd> or <kbd>Ctrl/Cmd</kbd> + <kbd>C</kbd> | Copy to the clipboard |
| <kbd>Ctrl/Cmd</kbd> + <kbd>S</kbd> | Save to `~/Pictures/Record Screen` |
| <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> | Choose where to save |
| <kbd>Esc</kbd> | Close without saving (while typing: cancel the text first) |

To record a video of the region instead, click **Record** in the same toolbar or press <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd>. The two buttons next to it choose the sound. This does not work on Wayland yet.

<details>
<summary><b>Drawing tools and their keys</b></summary>

| Tool | Key | Tool | Key |
| :--- | :--- | :--- | :--- |
| Rectangle | <kbd>R</kbd> | Highlighter | <kbd>H</kbd> |
| Ellipse | <kbd>O</kbd> | Text | <kbd>T</kbd> |
| Arrow | <kbd>A</kbd> | Numbered step | <kbd>N</kbd> |
| Line | <kbd>L</kbd> | Blur | <kbd>B</kbd> |
| Pen | <kbd>P</kbd> | Select / move | <kbd>V</kbd> |

Hold <kbd>Shift</kbd> for squares, circles and 45° lines. Undo with <kbd>Ctrl/Cmd</kbd> + <kbd>Z</kbd>. For passwords, crop them out instead of blurring.

</details>

> [!NOTE]
> Most Linux desktops use <kbd>Print</kbd> for their own tool. On Xfce and GNOME, Record Screen offers to take the key over the first time you open it. On other desktops, set that system shortcut to run `record-screen-desktop --screenshot`.

## Report a bug

1. Record the bug, then open the video under **Recent**.
2. On Linux, make the video shorter or smaller if you need to:
   - **Save trimmed copy** keeps the part between the two ends of the bar, in full quality. It may start up to about a second earlier than you chose. The original never changes.
   - **Export under 10 MB** makes an MP4 or a GIF of that part. A GIF has no sound. If text would get too hard to read, the app says so and suggests a shorter length.
3. Click **Bug report**, fill in what you know and copy the report.
4. Paste it into GitHub or Jira, and attach the video there yourself.

The report contains your operating system, displays, what was recorded and the app version. It never adds your user name, computer name, file paths or window titles. Videos from before this feature have no such details, so those fields start empty. A draft is kept until you quit the app.

## Shortcuts

These work from any app. You can change them under **Shortcuts**.

| Action | Keys |
| :--- | :--- |
| Start or stop recording | <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> |
| Pause or resume | <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> |
| Take a screenshot | <kbd>Print</kbd> (Windows and macOS: <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>2</kbd>) |
| Mute or unmute the microphone, before recording | <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> |
| Show or hide the launcher | <kbd>Ctrl/Cmd</kbd> + <kbd>Shift</kbd> + <kbd>L</kbd> |

The app starts with your computer and waits in the system tray, so the shortcuts always work. You can turn that off in **Settings**.

## Permissions and privacy

- **macOS** asks you to allow **Screen Recording** and **Microphone** in System Settings the first time.
- **Linux on Wayland** may ask you to confirm when you start a recording or take a screenshot.
- **Windows** and **Linux on X11** usually need no setup.

Once a day, when you open the app, it asks GitHub whether there is a newer version and shows a button if so. You can turn this off under **Settings → Check for updates**.

## Development

Record Screen is built with [Tauri 2](https://tauri.app), Rust and React. You need Rust 1.90 or newer and Node.js (CI uses version 24).

```bash
npm install
npm run dev
```

Start with the [architecture overview](docs/architecture/overview.md). Everything else is in [`docs/`](docs/).

## License

[MIT](LICENSE)
