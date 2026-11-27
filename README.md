---
category: Developer Tools
technologies:
  - Rust
  - egui
  - Windows API
learned:
  - Walking a file system with recursion without stopping at the first error
  - Writing a fuzzy matcher that scores results so the best one comes first
  - Turning settings text into types with FromStr and a custom error enum
  - Scanning on a second thread and sending the result through a channel
  - Calling the Windows API for a global hotkey and a tray icon
broke:
  - Scanning the user folder took 30 seconds until hidden folders and AppData were skipped
  - Checking for unknown commands before the quit command made quitting impossible
  - One wrong character in the byte order mark broke the first line of the settings file
  - The search box covered the first result because placing it moved the layout
  - The first default hotkey was already used by another program
preview: system
---

A keyboard launcher for Windows that finds your coding projects and opens them in the right editor. Press a key combination, type a few letters, press Enter.

![Quick Launch showing two Rust projects](https://raw.githubusercontent.com/SKS-0212/quick-launch/main/docs/search.png)

## Get it

1. Download `quick-launch-windows.zip` from the latest release.
2. Unzip it and move `quick-launch.exe` somewhere it can stay.
3. Double click it. Nothing else needs to be installed.

Windows may say "Windows protected your PC", because the program is not signed. Choose **More info**, then **Run anyway**. It runs on 64 bit Windows 10 and 11.

## Use it

| Keys | What happens |
|---|---|
| `Alt+Shift+Space` | Show or hide the search window |
| `Up` and `Down` | Move through the results |
| `Enter` | Open. A project with several editors shows them first, most used on top |
| `Ctrl+Enter` | Choose what to open with |
| `Esc` | Go back, or hide the window |

The tray icon has **Rescan**, **Settings**, **Start with Windows** and **Quit**.

## What it finds

A folder is a project when it holds one of these files.

| Project | Marker file | Editors offered, if installed |
|---|---|---|
| Rust | `Cargo.toml` | VS Code, RustRover |
| Flutter | `pubspec.yaml` | VS Code, Android Studio |
| Go | `go.mod` | VS Code, GoLand |
| Java | `pom.xml`, `build.gradle` | VS Code, IntelliJ IDEA, Android Studio |
| Node | `package.json` | VS Code |
| Python | `pyproject.toml`, `requirements.txt` | VS Code, PyCharm |

It can also search ordinary files and folders, and open them in their usual program.

## Settings

Choose **Settings** in the tray menu. One setting goes on each line.

```text
# Where to look for projects
folder|D:\Code

# Also search the files inside these folders
files|D:\Documents

# Open a file type with a particular program
open|.md|notepad.exe

# Change the keys that open the window (restart afterwards)
hotkey|Alt+Shift+Space

# Add an editor for a kind of project
Rust|Zed|zed.exe
```

Save the file, then choose **Rescan**. Everything is kept in `%APPDATA%\quick-launch`.

## How it works

The scanner walks your folders and stops at each project it finds. It skips build output, hidden folders and system folders. The result is saved, so the next start shows it at once while a fresh scan runs on a second thread.

Searching is a subsequence match: the letters you type must appear in order. Letters next to each other and letters at the start of a word score more.

The window is drawn with egui. The hotkey, the tray icon and the single instance check call the Windows API directly. Apart from those two libraries, the scanner, the matcher, the settings parser and the program search are written from scratch.

## Build it

```powershell
cargo test
cargo run --release
```

To make the download zip:

```powershell
.\scripts\package.ps1
```

To publish a version, set `version` in `Cargo.toml` and push a matching tag such as `v0.1.0`.
