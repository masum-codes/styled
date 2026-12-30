<p align="center"><img src="docs/images/icon.svg" width="96" alt="The icon of Styled: a window split into four blue panes of different sizes"></p>
<h1 align="center">Styled</h1>
<p align="center">A shell for Windows 11 in one style: a floating bar of glass, a dynamic island, its own Start, file explorer, menus, widgets and more.</p>
<p align="center">
<a href="https://github.com/masum-codes/styled/releases/latest"><b>Download styled.exe</b></a> ·
<a href="#everything-in-it">Everything in it</a> ·
<a href="CHANGELOG.md">Changes</a> ·
<a href="#privacy">Privacy</a>
</p>

![The bar, Start, quick settings and the dynamic island, over a sample wallpaper](docs/images/desk.jpg)

Styled takes the place of the taskbar, Start, Alt+Tab, quick settings, notifications and folder windows. It is one native
program written in Rust, drawn by the compositor Windows itself uses. No browser engine, no background service, no account, no
administrator rights.

**[▶ Watch the preview video](docs/images/preview.mp4)** (one minute, every feature)

![A short look at Styled](docs/images/preview.gif)

> The pictures and the video are put together from views the program draws itself, filled with sample content. Names, messages,
> songs and numbers in them are made up.

## Everything in it

### The bar

Islands of glass for whatever you want to have in sight: apps, date and weather, memory, processor, disks, network, AI plan
limits, GitHub activity, screen time, wallpaper, and the icons of apps in the background. Drag them to reorder them, or put the bar anywhere on the
screen. Windows show live previews; dragging a preview moves the window. **Scroll over an app to change only its volume.** The bar can hide
by itself, and works on every screen. Hold one app over another for a moment to put both in a folder.

### The top bar

A second bar at the top of the screen, for whoever wants one: *Settings → Bar → Bar at the top*. You choose what it shows, how high and wide it is,
and whether it has a background. What is on it leaves the other bar. The mark at its left end opens a menu with settings, file explorer, sleep,
shut down and more.

![The top bar with its menu](docs/images/topbar.jpg)

### The dynamic island

A pill at the top of the screen that is there when it has something to say: music with its song words, a timer, who is calling, new
messages, a new Bluetooth device, a full battery, Caps Lock, downloads, the volume. It is made of the same glass as the rest, and hides when there is
nothing to show, if you like.

![The dynamic island with a message, and a notification list](docs/images/island.jpg)

### Start and search

The Windows key opens Start; <kbd>Win</kbd>+<kbd>Space</kbd> opens a search in the middle of the screen, which can be dragged anywhere. Both find apps, games,
files, sums, pages on the web, and the settings of Windows and of Styled. A few words have a meaning of their own: `timer 10`, `yt lo-fi`, `gh rust`.
What you copied before is found too.

![Search and Start](docs/images/start.jpg)

### Files

Its own file explorer, with tabs, pins, quick access, drives with their free space, icons in the navigation, a view for every
folder, properties in the same style, and a slim window for copying and moving that asks before it replaces anything. It does not touch the File Explorer of
Windows, and a switch gives folders back to that one.

![The file explorer, properties and a file transfer](docs/images/files.jpg)

### Clipboard, emoji, GIFs, screenshots

<kbd>Win</kbd>+<kbd>V</kbd> opens what you copied: texts, links, colours, files and pictures, with search and pins, and next to it emoji, kaomoji, symbols and GIFs.
A screenshot waits in the pill for a few seconds: drag it into a chat, or draw on it.

![Clipboard, emoji and kaomoji](docs/images/clipboard.jpg)

### Quick settings, volume, notifications

Wi-Fi, Bluetooth, sound output, brightness of external monitors too, power mode, night light, *Keep awake*, a colour picker, and a **mixer with a volume for
every app**. Notifications come in the style of the rest, with a list, a badge in any colour, and *Do not disturb* in step with Windows.

![Quick settings, mixer and weather](docs/images/quick.jpg)

### Widgets on the desktop

Clock, world clocks, focus timer, calendar, weather, music, photos, sound, computer, to-dos and more, in three sizes, and all of them together can be made smaller or larger.
The rings of the computer can have a colour each. They stay where they are until you choose *Allow dragging*.

![Widgets](docs/images/widgets.jpg)

### Styled Mate

A small character on the desktop, if you want one: *Settings → Mate*. There are ten, each with movements of its own. They walk, sit on your windows, climb,
sleep, put on headphones and dance when music plays, and can show messages and calls. Drag it, or double right-click it for a ring of buttons. It wears the style of Styled or one of its own.

![The ten characters dancing with their headphones on](docs/images/mate.jpg)

### Speak any language, type English

<kbd>Win</kbd>+<kbd>C</kbd>, speak Bengali or any of 76 other languages, and the English is typed live wherever the cursor is. It needs a free key for Google's Gemini,
which you add yourself in *Settings → Voice typing*.

### The rest

- **Window layouts**: drag a window to the top of the screen and drop it on a part of a layout. A set of windows can be saved and opened again, each in its place.
- **Alt+Tab** with live windows: type to filter, press a number to jump.
- **Right-click menus** of the desktop and of files in the same style.
- **AI plan limits** of Claude, Codex, Antigravity and [anything else](#limits-from-anywhere), one small ring each.
- **Settings app of Windows** in the colours, glass and corners of Styled, with a side menu that moves smoothly, if you leave that switch on.
- **Looks**: sixteen styles of glass, six of them with colours of their own, light and dark, accent, colour of the icon, corners, transparency, fonts, sizes.
- **Setups**: one click for a whole look with wallpaper, bars and widgets. Six are there, and your own can be saved.
- **Hot corners**: push the pointer into a corner of the screen for search, Start, the desktop and more. Off until you choose.
- **Wallpapers** of its own, still or animated, or any picture, GIF or video of yours. Six of them move with the sound of the computer and its beat.
- **Share your look**: one click copies it as a code. Whoever uses it in their Styled gets the same style, bars, widgets, cursors and wallpaper,
  without the internet. It holds nothing private, and your own look can be put back.
- **Movement** of its own: windows grow out of their icon and go back into it. There is a calm style, three speeds, and none at all when Windows is told so.
- **Every language**: it follows the language of Windows, or stays English if you like. English and Polish are built in; more than 130 others are translated once by Gemini, with your free key.
- Keyboard control everywhere, and names and values for screen readers.

![Settings: appearance and window layouts](docs/images/settings.jpg)

Everything can be switched off on its own, and *Settings → General → Use Styled* gives all of Windows back at once.

## Getting it

Download `styled.exe` from the [latest release](https://github.com/masum-codes/styled/releases/latest). It is one file:

```
styled.exe --try        beside the Windows taskbar, changes nothing
styled.exe              the real thing
styled.exe --install    copies it to your programs, with a shortcut (or the button in Settings → About)
```

The file is not signed, so Windows may warn about it the first time. Needs Windows 11 on x64. So far it has run on one build of
Windows, 26300.

An installed **Smooth is replaced**: settings, notes, lists and the clipboard come along.

**Start with Windows** begins at the moment you sign in, before the desktop is there, so the Windows taskbar should not show first.

**Updates** come only when you want them: *Settings → About → Check for updates* looks for a new version, and becomes *Update* when there is one. If a new version does not start, the old one takes its place again.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it. Settings and the rest live in `%LOCALAPPDATA%\Styled`;
`config.toml` can be edited by hand.

## Keys

| Keys | |
|---|---|
| <kbd>Win</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>Space</kbd> | search in the middle of the screen |
| <kbd>Win</kbd>+<kbd>C</kbd> | speak any language, type English |
| <kbd>Win</kbd>+<kbd>V</kbd> | clipboard, emoji, GIFs; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>B</kbd> | icons of apps in the background |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| scroll over an app | the volume of that app |
| right click | menu |

*Settings → Keyboard shortcuts* changes them, and each can be handed back to Windows.

## Your taskbar always comes back

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Styled quits, crashes or is killed, that one puts the taskbar back.
- No system file is touched and no administrator rights are needed.
- Styled puts code into one other program only: the Settings app of Windows, to give it its style. A switch, *Settings → General*, turns
  that off.
- If all else fails: `styled --restore`.

## Privacy

There is no telemetry and no account. GitHub is asked for a new version only when you press *Check for updates*. Everything else talks to the network only once you
switch it on:

| | |
|---|---|
| New versions | nothing about you, to [GitHub](https://github.com/masum-codes/styled/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GIFs | what you search for there, to [GIPHY](https://giphy.com), with your own key |
| Voice typing | your voice while it listens, to Google's Gemini, with your own key. With a free key Google may use it to improve its products |
| A language that is not built in | the texts of this program, and nothing of yours, to Google's Gemini, with your own key |
| Words of songs | title and artist of the song, to [LRCLIB](https://lrclib.net) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | asked by the programs of Claude, Codex and Antigravity themselves, or from the addresses you add. Styled never sees a password |

Keys are encrypted by Windows and stay on this computer. So does the clipboard list, which leaves out what password managers mark as private.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs.
- Only tested with made-up data: battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## Building it

Get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then run `cargo build --release`; the program is in `target\release`.

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/mate`](crates/mate) | the characters of the desktop: how they move, and how they are drawn |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.

## Licence and credits

Copyright © 2026 **Masum**. Styled is free software under the [GNU GPL, version 3](LICENSE): anyone may use, study, share and change it, and
versions that are passed on stay free as well.

Styled is a modified version of [Smooth](https://github.com/fursonek/smooth) 0.5.0, © 2026 Smooth contributors, changed since December 2026;
[CHANGELOG.md](CHANGELOG.md) lists what. The style for the Settings app of Windows is made from the Windhawk mod
[Windows 11 Settings Styler](https://github.com/m417z/my-windhawk-mods) by m417z, GPL-3.0. The arrangement of the search, the style *Flipside*, hot
corners and setups follow [Flipside](https://github.com/blixfncs123-blip/Flipside) by blixfncs123-blip, MIT. The cursors are our own drawings, inspired by the
[Windows 11 Cursors Concept](https://www.deviantart.com/jepricreations) of Jepri Creations. `motion`, `shapes` and `compose` can also be used under MIT or
Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0. Everything else is in [NOTICE](NOTICE).

Styled is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
