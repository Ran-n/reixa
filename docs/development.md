<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:48:24.615680
+ Revised: 	2026/12/25 16:57:41.821428
-->

# Development guide

[README](../README.md) · [User guide](user-guide.md) · **Development guide** · [Design decisions](design-decisions.md)

How to build, test and release Reixa. Start with [Layout](#layout).

**Contents:** [Get the code](#get-the-code) · [Layout](#layout) · [Checks](#checks) · [Trying a build](#trying-a-build) · [Translations](#translations) · [Pictures](#pictures) · [Releases](#releases) · [Signing keys](#signing-keys)

## Get the code

| Forge | HTTPS | SSH |
|---|---|---|
| GitHub | `https://github.com/Ran-n/reixa.git` | `git@github.com:Ran-n/reixa.git` |
| GitLab | `https://gitlab.com/Ran-n/reixa.git` | `git@gitlab.com:Ran-n/reixa.git` |

You need Rust (the version is pinned in `rust-toolchain.toml`) and the Visual Studio Build Tools with the C++ workload.

## Layout

```
crates/
├── app/reixa/            entry, start and end, the keeper's thread, wiring; tests draw the window
├── model/
│   ├── layout/           what is saved: layouts, grids, rules, settings
│   ├── placement/        which window goes in which cell
│   └── update/           the updater's rules, without a window
├── ui/
│   ├── shared/           every Slint screen and its translations
│   ├── texts/            what the Rust side words
│   └── update/           the update bar and Settings › Updates
├── platform/
│   ├── windows/          windows, monitors, drags, shortcuts, single instance
│   ├── desktop/          replacing the program, administrator rights, the installed-app record
│   ├── network/          HTTPS
│   ├── logging/          the log file
│   └── storage/          whole-file JSON saves
└── tools/                signing, asset names, a local forge for tests
packaging/                the installer and the licences Reixa shows
```

## Checks

Run `bash scripts/ci.sh` before every push: formatting, Clippy with warnings as errors, every test and `cargo audit`.
GitHub runs it only for pull requests, or by hand with `gh workflow run ci.yml --ref <branch>`.

One test is left out of the default run because it goes online. It activates Reixa's test licence against the real server:

```bash
REIXA_LICENCE_TEST_KEY=<key> cargo test -p reixa --lib -- --ignored
```

## Trying a build

`REIXA_DATA=<folder>` starts a copy beside the real one: its layouts are in that folder, it has its own name for Windows, and it never
looks for updates by itself. The licence is the account's.

`reixa.exe --quit` asks the running copy to save and end; the installer does so, as the person who started it, before it replaces it, and stops if the copy is still running 45 seconds later. `--minimized` starts without a window.

Debug builds also read `REIXA_RELEASE_TARGET`, `REIXA_UPDATE_SOURCES`, `REIXA_UPDATE_KEY` and `REIXA_UPDATE_DIR`, so an update can be tried
against a local server. Release builds ignore them.

## Translations

The screens' texts are in `crates/ui/shared/lang/gl/LC_MESSAGES/reixa-ui-shared.po`; a text without a line there shows in English. The Rust side's are
in `crates/ui/texts`, where a missing one doesn't compile.

## Pictures

The app's tests draw every screen into `target/pictures`. Look at them after changing a screen. `python scripts/screenshots.py` makes the
README's picture from them. The logo is drawn twice, in `assets/logo-animated.svg` and `stained.slint`: change both.

## Releases

| Runner | Target | Files |
|---|---|---|
| `windows-2022` | `windows-x86_64` | `reixa-X.Y.Z-windows-x86_64-portable.exe`, `reixa-X.Y.Z-windows-x86_64-setup.exe` |

1. Run `bash scripts/ci.sh`.
2. Set the version with `cargo set-version --workspace X.Y.Z` and give it its section in CHANGELOG.md. Commit.
3. Tag it (`git tag -a vX.Y.Z -m vX.Y.Z`) and push the branch and the tag to every forge.
4. `release.yml` checks the tag, builds both files, tests the installer, attests them and makes a draft release.
5. From the tag's checkout, run `scripts/release.ps1`. It needs `b3sum` 1.8.7 first in `PATH`. It checks the draft's files, signs them, publishes on both forges and checks the result.

`packaging/windows/build-installer.ps1` builds the installer and `test-installer.ps1` tests it. The test refuses to run where Reixa is installed.

An all-users update leaves these in Reixa's folder, for a look when one fails: `reixa-update-setup.log` (the installer's log), `reixa-setup.pid` (its process
id, deleted when it finishes), `reixa-update.reason` (why the administrator's run refused), `reixa-update-setup-X.Y.Z.exe` and `reixa-update-temp`. The
uninstaller takes them. The file names in `crates/model/update/src/install` and `packaging/windows/reixa.iss` must agree. The installer keeps accepting what
older versions pass it: `/WAITQUIT`, `/PENDING`, `/REOPEN`, `/DIR` and `/LOG`.

## Signing keys

The public keys are in `crates/model/update/src/signature/keys.rs` and the README. The first signs every release; the second is kept apart, for the day the
first is lost. The secret key is kept encrypted, outside the repository, and is only ever piped into the tool:

```bash
gpg --batch -q -d ~/.release-keys/reixa-release-signing.key.gpg | reixa-sign sign - <file>...
keepassxc-cli show -s -a Password <database> "<entry>" | reixa-sign sign - <file>...
```
