<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:52.674162
+ Revised: 	2026/12/27 01:44:13.899939
-->

<div align="center">

<img src="assets/logo-animated.svg" width="160" alt="Reixa's logo: a stained glass window with a sun crossing its uneven panes">

# Reixa

### Your windows, where you left them

Reixa divides your monitors into grids and keeps each window in its cell. Move one by accident and it goes back.
It is for people who keep many windows open at once on Windows.

**[Download for Windows](https://github.com/Ran-n/reixa/releases/latest)**

[GitHub releases](https://github.com/Ran-n/reixa/releases) · [GitLab releases](https://gitlab.com/Ran-n/reixa/-/releases)

[![Latest version](https://img.shields.io/github/v/release/Ran-n/reixa?label=version&color=3247d6)](CHANGELOG.md)

<img src="assets/screenshots/window.svg" width="900" alt="Reixa's window: four monitors side by side, one divided into three rows of four cells with a named window in most of them">

<a href="#why-reixa">Why Reixa?</a> · <a href="#a-session-in-reixa">A session</a> · <a href="#download-and-install">Download</a> · <a href="#getting-started">Getting started</a> · <a href="#privacy-and-your-data">Privacy</a> · <a href="#questions">Questions</a> · <a href="#run-from-source">Run from source</a> · <a href="#technical-details">Technical details</a>

</div>

---

## Why Reixa?

Arranging a dozen windows takes minutes, and one careless drag undoes it. Reixa remembers the arrangement and holds it.

- **Windows stay put.** One that moves or changes size by itself returns to its cell.
- **You decide what joins.** Hold **Shift** while you drag a window and drop it on a cell, or pick it from the cell's list. Nothing joins by itself unless you write a rule for it.
- **Any grid, on any monitor.** Choose rows and columns, drag the lines between them, merge cells. Monitors without a grid are left alone.
- **Several layouts.** Keep one for each kind of work and switch from the tray or with a shortcut.
- **Out of the way.** Reixa lives beside the clock and opens its window only when you ask.

---

## A session in Reixa

1. **Open Reixa** from its icon beside the clock and click the monitor you want to arrange.
2. **Choose 3 rows and 4 columns** in the panel on the right. The picture shows the twelve cells.
3. **Hold Shift and drag a window** over that monitor. The cells light up; drop the window on one and it takes its shape.
4. **Drop another window on a cell that is taken** and it settles on top of the one there, which stays. Hold **Ctrl** as well and the two change places.
5. **Drag a window out without the key** and it leaves the grid and stays where you put it.

---

## Download and install

Reixa is for Windows 10 (version 1809) or newer, 64-bit. Get it from the
[latest release](https://github.com/Ran-n/reixa/releases/latest), or from [GitLab](https://gitlab.com/Ran-n/reixa/-/releases).

| File (`X.Y.Z` is the version) | What it is |
|---|---|
| **`reixa-X.Y.Z-windows-x86_64-setup.exe`** | **The installer. Pick this one.** It installs Reixa for everyone on the computer, so Windows asks for administrator permission; you can choose to install it only for you, which needs none. It adds a Start menu entry, an optional desktop shortcut and an uninstaller. |
| `reixa-X.Y.Z-windows-x86_64-portable.exe` | The portable version: one file that runs from wherever you put it. |

Reixa needs a licence key; its first screen links to the page that says how to get one. It offers new versions by
itself and installs them when you say so. A copy installed for everyone asks for
administrator permission each time. Your layouts are kept when you update and when you uninstall.

> [!NOTE]
> Reixa isn't code-signed for Windows, so SmartScreen may warn that the publisher is unknown. Choose **More info**, then
> **Run anyway**.

<details>
<summary><b>Check that a download is genuine</b></summary>

Each file has a `.b3` checksum and a `.minisig` signature beside it:

```bat
b3sum --check reixa-X.Y.Z-windows-x86_64-setup.exe.b3
```

With [minisign](https://jedisct1.github.io/minisign/), either release key is right; the first signs every release and the second is
its backup:

```bat
minisign -Vm reixa-X.Y.Z-windows-x86_64-setup.exe -P RWSy2IE8AtkI46qPhjac6T9bWLKPGiWhPB+z3GLOOOeTdmXXqIcoh7Jd
minisign -Vm reixa-X.Y.Z-windows-x86_64-setup.exe -P RWSWM5sS1RaurYJh51KY6eNWa/ztkSMBuPh175ykJ63GNoVPnE2vPywO
```

In hex, as Reixa has them built in:

- signing key: `aa8f86369ce93f5b58b28f1a25a13c1fb3dc62ce38e7937665d7a8872887b25d`
- backup key: `8261e75298e9e3566bfced912301b8f875ef9ca427adc636854f9c4daf3f2c0e`

GitHub also records which build made each file:

```bat
gh attestation verify reixa-X.Y.Z-windows-x86_64-setup.exe --repo Ran-n/reixa
```

</details>

---

## Getting started

1. Run the installer and open **Reixa** from the Start menu.
2. Enter your licence key.
3. Click a monitor in the picture to give it a grid.
4. Set its rows and columns.
5. Hold **Shift**, drag a window over the grid and drop it on a cell.

The [user guide](docs/user-guide.md) covers every part of Reixa.

---

## Privacy and your data

- **No account, no telemetry.** Reixa sends nothing about what you do or which windows you have open.
- **The licence check.** Activating sends your key, this computer's name and Reixa's version to `clavren.breren.com`; after that, a signed check once a day. Reixa works for 30 days without internet.
- **The update check.** Reixa asks GitHub and GitLab for the latest version when it starts and every hour while it is open. Turn it off in **Settings › Updates**; without a licence it always looks, because Settings can't be opened then.
- **Your layouts stay on your computer,** in `%APPDATA%\Breren\reixa`. They include the titles of the windows in your grids.
- **The licence is stored encrypted** for your Windows account, in the same folder.

---

## Questions

<details>
<summary><b>Is it free?</b></summary>

Under the [PayBack License (PBL) v2.1](LICENSE), personal and non-commercial use is free and commercial use shares its revenue. Every
copy needs a licence key.

</details>

<details>
<summary><b>Can I use one key on two computers?</b></summary>

No: one key, one computer. To move it, write to ran.hash@proton.me and ask for it to be freed.

</details>

<details>
<summary><b>Which windows can it hold?</b></summary>

Almost any. The exception is a program running as administrator, which Windows doesn't let Reixa move.

</details>

<details>
<summary><b>How do I update it?</b></summary>

A bar at the top of the window offers each new version. **Update and restart** installs it.

</details>

<details>
<summary><b>What does the name mean?</b></summary>

*Reixa* is Galician for a lattice or window grille.

</details>

<details>
<summary><b>How do I report a problem?</b></summary>

Open an issue on [GitHub](https://github.com/Ran-n/reixa/issues) or [GitLab](https://gitlab.com/Ran-n/reixa/-/issues).
[CONTRIBUTING.md](CONTRIBUTING.md#reporting-bugs) says what to include.

</details>

---

## Run from source

You need [Rust](https://rustup.rs/) and the Visual Studio Build Tools with the C++ workload.

```bat
git clone https://github.com/Ran-n/reixa.git
cd reixa
cargo run
```

**Test it:** `bash scripts/ci.sh`

**Build it:** `cargo build --release -p reixa`

The [development guide](docs/development.md) has the rest.

---

## Contributing

Contributions are welcome; [CONTRIBUTING.md](CONTRIBUTING.md) explains how. Contributors are recorded in
[CONTRIBUTORS](CONTRIBUTORS), which is also the license's revenue-share record.

---

## Technical details

| Document | What's in it |
|---|---|
| [User guide](docs/user-guide.md) | Every part of Reixa, and troubleshooting |
| [Development guide](docs/development.md) | Layout of the code, tests, releases and signing keys |
| [Design decisions](docs/design-decisions.md) | Why Reixa works as it does |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to report, suggest and contribute |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each version |
| [CONTRIBUTORS](CONTRIBUTORS) | Ownership and revenue shares |

**Built with** Rust and [Slint](https://slint.dev).

**Credits:** the libraries' licences are inside Reixa, in **Settings › About › Read the licence**. The installer's Galician texts are
Inno Setup's user-contributed translation by MdL.

---

## License

[PayBack License (PBL) v2.1](LICENSE): free for personal and non-commercial use; commercial use shares its revenue.

---

<div align="center">

<a href="https://breren.com"><img src="assets/breren-logo.svg" width="56" alt="Breren's logo"></a>

Made by **[Breren](https://breren.com)**

</div>
