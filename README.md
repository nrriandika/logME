# logME

A small Windows tray application for keeping a work journal in your Obsidian vault. Press a
shortcut, write what you did, press Ctrl+Enter. logME adds it to today's log and builds your
daily, weekly and monthly reviews from those logs.

Everything is plain Markdown in one folder of your vault. There is no account, no telemetry
and no network access. If you uninstall logME, your notes stay where they are.

## Install

1. Download `logME_<version>_x64-setup.exe` from the
   [latest release](https://github.com/nrriandika/logME/releases/latest).
2. Run it. It installs for the current user and does not need administrator rights.
3. The installer is not code signed, so Windows SmartScreen may warn you. Choose **More info**,
   then **Run anyway**.

logME needs the WebView2 runtime, which is part of Windows 11; on a computer without it, the
installer downloads it from Microsoft. To build the installer yourself, see [Build](#build).

At first start, choose your vault. logME creates a `logME` folder in it and never changes
anything outside that folder.

To try it without touching your own notes, choose the `sample-vault` folder of this repository.

## Use

| Keys | Action |
| --- | --- |
| Ctrl+Alt+W, anywhere | Open or close quick capture (can be changed in Settings, which also lists these keys) |
| Ctrl+Enter | Save the entry |
| Esc | Close quick capture and keep the text for later. Cancel editing an entry. |
| Ctrl+1 to Ctrl+5 | Today, Logs, Projects, Reviews, Settings |
| Ctrl+N | Go to the capture field on the Today screen |
| Ctrl+B | Collapse the sidebar to icons, or expand it |
| Up and Down | Move between days in the log list |

Closing the main window leaves logME in the tray. Quit from the tray menu.

In the tag field, a space or comma ends a tag. Each tag can be removed again, and Backspace
removes the last one.

Point at an entry on the Today screen, or go to it with Tab, to edit, copy or delete it. Editing
keeps the time. A deleted entry is removed from the daily log, and logME keeps no copy of it.

Theme and density (Compact, Default or Comfortable) are in Settings.

### What goes where

```text
logME/
├── Daily/2027/01/2027-01-04.md    entries, tasks, blockers, lessons
├── Weekly/2027/2027-W01.md        ISO weeks, Monday to Sunday
├── Monthly/2027/2027-01.md
├── Projects/                      one note per project
├── Inbox/                         entries that could not be added to a daily log
├── Knowledge/                     yours, logME does not write here
└── Templates/Daily.md             used for new daily logs, edit it as you like
```

You can edit all of these in Obsidian while logME is running.

### Tasks

Tasks are ordinary checkboxes: `- [ ] Text [[Project]] #p1`. `#p1`, `#p2` and `#p3` mean high,
medium and low. Moving unfinished tasks to today copies them and marks the original `- [>]`, so
a task is open in one place only. Only checkboxes are moved, not plain bullets. Turn on
automatic moving in Settings.

### Reviews

Reviews only count and quote what you recorded, with links to the day. These tags decide where
an entry appears:

| Tag | Section |
| --- | --- |
| `#win` | Key accomplishments, major achievements |
| `#improvement` | Technical improvements. Entries that report a change with numbers, such as "reduced from 2.4s to 180ms", are included without the tag. |
| `#impact` | Business impact |
| `#learning`, or the category Learning | Professional development |

The generated part of a review sits between two `logme:` comments. Text outside them is kept
when you save the review again. If you edited the part between them, logME asks first and keeps
a copy of the old file. The daily review is added to the end of that day's log.

Last week's and last month's reviews are created automatically if they are missing. You can
turn this off in Settings.

## Data safety

- Files are replaced in one step after the new content has been written to disk, so a crash
  leaves either the old file or the new one.
- Before replacing a file, logME checks that it still has the content that was read. If
  Obsidian changed it in between, the entry is added to the changed version.
- If a daily log is locked or damaged, the entry is saved to `Inbox/` and logME tells you.
- If the vault is missing, for example on an unplugged drive, nothing is created and your text
  stays in the capture window.

One gap remains. If another program replaces a file by renaming a new one over it (some sync
tools do) in the instant between that check and the save, its change can be lost.

Settings and backups are in `%LOCALAPPDATA%\local.logme.journal`.

## Develop

You need [Node.js](https://nodejs.org) 22 or later and [Rust](https://rustup.rs), with either
toolchain:

- **MSVC** (the usual choice): install the Visual Studio Build Tools with "Desktop development
  with C++".
- **GNU** (no Visual Studio needed): `rustup default stable-x86_64-pc-windows-gnu`. The included
  `.cargo/config.toml` uses the linker that comes with Rust. `windres`, from any MinGW
  distribution, must be on the PATH for the application icon.

```powershell
npm install
npm run tauri dev      # run with live reload
```

To keep development away from your own settings, set `LOGME_CONFIG_DIR` to an empty folder
before starting the application.

| Command | What it does |
| --- | --- |
| `npm run test:core` | Rust tests: parsing, safe writes, external edits, dates, reviews, carryover |
| `npm test` | UI unit tests |
| `npm run check` | Type and accessibility checks for the UI |
| `npm run e2e` | Clicks through the real release build on temporary vaults. Presses Ctrl+Alt+Shift+F11, so leave the keyboard alone while it runs. |
| `npm run perf` | Measures the release build |
| `npm run sample` | Rebuilds `sample-vault` |

To change the application icon, run `npx tauri icon "Lavender L logbook glyph.png" -o
src-tauri/icons` with another square PNG.

Close logME before `e2e` and `perf`. How the code is organised and why is in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Build

```powershell
npm install
npm run tauri build
```

This produces `target\release\logme.exe` and an installer in `target\release\bundle\nsis`. The
first build downloads the NSIS installer tools. With the GNU toolchain, `logme.exe` needs
`WebView2Loader.dll` next to it; the installer includes it.

## Measurements

Measured with `npm run perf` on 1 January 2027: release build, Intel Core i7-1165G7, 16 GB
RAM, Windows 11, a temporary vault with 750 daily logs. Your numbers will differ.

| Measurement | Result |
| --- | --- |
| Start to visible window | median 1.16 s, max 1.28 s (5 starts) |
| Start to dashboard with data | median 1.35 s, max 1.49 s (5 starts) |
| First start ever, with a new WebView2 profile | 1.41 s (1 start) |
| Shortcut to capture window | median 30 ms, max 77 ms (10 presses) |
| Save, until the entry is on disk | median 10 ms, 95th percentile 14 ms, max 48 ms (60 saves) |
| Ctrl+Enter until the form is clear again | median 15 ms, 95th percentile 52 ms, max 54 ms (30 saves) |
| Search in 750 logs | median 39 ms, max 57 ms (10 searches; 80 ms median in earlier runs) |
| Idle memory in the tray | 79 MB in 7 processes |
| Idle memory with the main window open | 144 MB in 8 processes (135 MB in three later starts) |
| `logme.exe` / installer | 5.3 MB / 1.7 MB |

Memory is the private working set, the figure Task Manager shows, added up over logME and its
WebView2 processes. `logme.exe` itself uses about 4 MB; the rest is WebView2. Committed private
memory is higher: 141 MB in the tray and 220 MB with the main window open. Idle memory was read
10 seconds after start. The starts were warm: Windows had already loaded the WebView2 files.
