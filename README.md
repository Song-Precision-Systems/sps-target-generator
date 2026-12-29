# SPS Target Generator

Design precision rifle targets and print them at true size.

SPS Target Generator is a free, open source Windows app. Pick a target, set your distance and units, and every angle on the sheet is sized for that distance. The preview shows the sheet as you change it. When it looks right, print it or save it as a PDF, PNG or SVG.

**[Download for Windows](https://downloads.songprecisionsystems.com/target-generator)** (Windows 10 and 11, 64-bit)

![The app window: sections down both sides, the Target section open on the left and a sight-in grid on a Letter sheet in the middle](docs/app.png)

## Targets

There are eleven styles. Each name links to a sample PDF.

| Style | Use |
| --- | --- |
| [Sight-In Grid](docs/targets/sight-in.pdf) | Zeroing. Count squares from the aim point to your group to see how far to adjust. |
| [Dot Drill](docs/targets/dot-drill.pdf) | Precision practice on rows of dots in changing sizes. |
| [Load Development](docs/targets/load-dev.pdf) | One bull per load, labeled with its powder charge or seating depth. |
| [Tall Target](docs/targets/tall-target.pdf) | Checking that a scope moves as far as it says. |
| [Box Test](docs/targets/box-test.pdf) | Checking that a scope tracks around four corners and returns to zero. |
| [Multi-Bull](docs/targets/multi-bull.pdf) | Several groups on one sheet of ringed bulls. |
| [Diamond Grid](docs/targets/aim-grid.pdf) | Evenly spaced aim points. |
| [Angular Ladder](docs/targets/ladder.pdf) | Measuring holds and adjustments on rulers marked in angles. |
| [Reduced Steel](docs/targets/steel.pdf) | Plates shrunk to look the way full-size steel does at longer distances. |
| [ELR Plate Rack](docs/targets/plate-rack.pdf) | Racks of plates shrunk to look the way they do at extended long range. |
| [Blank Grid](docs/targets/blank.pdf) | Just the grid. |

## Features

- **Units:** inches, centimeters or millimeters for sizes, yards, meters or feet for distance, and MOA, MIL or IPHY for angles. Most sizes can be typed as a length or an angle, such as `1 in` or `0.1 MIL`.
- **Conversions:** one size shown in every unit at your distance, with 0.25 MOA and 0.1 MIL clicks.
- **Layout:** rows, columns and spacing that fit the sheet by themselves or are set by you. On styles made of separate targets, each one can have its own position and size.
- **Grid and Aim Points:** square size, line style, thickness, color, shape and center dot. The center aim point can look different from the ones around it. The grid can fill the width exactly or end on whole squares, and the size of its small squares is always shown.
- **Zeroing Dot:** an estimate of where to hit up close for a zero farther out, from your scope height and muzzle velocity. Confirm the zero at its real distance.
- **Paper:** Letter, Legal, Tabloid, A4, A3 or a custom size.
- **Large Targets:** one target split across several sheets to tape together, up to 10 ft on a side, with overlap and alignment marks. Nothing prints between the sheets where they join.
- **Save Ink:** prints and saves sheets with about 8 to 21% less ink, depending on the target. It leaves tiny gaps inside solid shapes, thick lines and grid lines. Sizes, edges and colors stay the same.
- **Data Card:** boxes for the date, distance, conditions, rifle, cartridge, reloading data and notes, printed under the target.
- **Presets:** save a target with all of its settings and load it again later.
- **Click to Edit:** click anything on the sheet to open its setting. Right-click a target to edit, duplicate, center or delete it.
- **Undo and Redo,** keyboard shortcuts, and command search with `Ctrl+K`.

## True Size

Lengths are stored as whole nanometers, so inch and metric sizes are both exact. MOA and MIL are sized with real trigonometry, not a rule of thumb.

The tests read finished PDFs back and measure them. They cover every style on every paper size and fail if anything measured is more than 0.001 in from where it belongs. The exact measurements of every style are also saved in the code, and a release is only built if they still match to the nanometer.

Your printer has the last word, so check it:

1. Print at 100%, or Actual Size. Printing from the app asks for this by itself.
2. Measure the 1 in and 25 mm bars at the bottom of the sheet with a ruler.
3. For a closer look, print the calibration sheet from the Help menu.

## Files

Everything the app needs is in the folder you install it to, which is `%LOCALAPPDATA%\SPS Target Generator` unless you pick another.

| Item | Contents |
| --- | --- |
| `sps-target-generator.exe` | The app, with its fonts built in |
| `uninstall.exe` | The uninstaller |
| `data\settings.json` | Your settings, window position, current target and presets |
| `data\settings.json.bak` | The save before that, used if `settings.json` is damaged |
| `data\cache` | Temporary files, safe to delete while the app is closed |
| `licenses` | The licenses of the app and its fonts |

Close the app before editing `settings.json`. Deleting it starts the app fresh. Updates never touch it, and uninstalling keeps it unless you choose to delete app data.

Windows itself keeps the shortcuts, the entry in Installed Apps, and WebView2, which draws the window. If the app can't write to its own folder, such as in Program Files, `data` goes in `%LOCALAPPDATA%\SPS Target Generator` instead.

## Security

- **Public Code:** GitHub builds every release from the code in this repository.
- **Signed Releases:** releases are signed with our own key. The installer and the app's updater check that signature and install nothing if it doesn't match.
- **Works Offline:** the app needs no account. It looks for updates on GitHub when it starts and once a day while open, which can be turned off in Settings. An update is only installed when you choose to, with its progress shown in the app.

The installer needs the internet, since it always gets the newest version. It has no Windows certificate yet, so Windows may show a SmartScreen notice. It is also on the [Releases](https://github.com/Song-Precision-Systems/sps-target-generator/releases/latest) page.

## Building from Source

This part is only for developers. To use the app, just [download the installer](https://downloads.songprecisionsystems.com/target-generator).

To build it yourself, you need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22.12 or newer, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```
npm ci
npm run tauri dev
```

To make the installers, run `npm run tauri build`. To run the tests:

```
npm run build
cargo test --workspace
```

Releases are made for Windows only. The code is also set up to build and test on macOS and Linux, where printing opens the PDF in your viewer.

### Command Line

`sps-cli` makes sheets without opening the app, using each style's starting settings:

```
cargo run -p sps_cli -- target --style tall-target --paper a4 -o target.pdf
cargo run -p sps_cli -- calibration -o calibration.pdf
cargo run -p sps_cli -- help
```

### Project Layout

| Folder | Contents |
| --- | --- |
| `crates/core_engine` | Units, settings, layout and every target |
| `crates/export_engine` | PDF, PNG and SVG files, and what a printer gets |
| `crates/accuracy_engine` | The tests that measure every sheet and file before a release |
| `crates/sps_cli` | The command line tool |
| `src` | The interface, in React and TypeScript |
| `src-tauri` | The desktop app: windows, printing, presets and updates |
| `installer` | The installer that always gets the newest release |
| `docs` | Screenshot and sample targets |

## Reloading

Charges and seating depths printed on a sheet are only labels, not load data. Always work from published load data.

## License

[GPL-3.0-or-later](LICENSE). The included fonts are under the [SIL Open Font License](crates/core_engine/assets/fonts/OFL.txt).
