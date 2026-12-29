<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:15.000557
+ Revised: 	2026/12/29 10:20:26.649095
-->

# Changelog

All notable changes to Reixa. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- Changed the pinned commit of Clavren 0.7.0, the licence check, to the one its tag has since its history was rewritten. The code Reixa uses is the same.

### Security

- Updated zbus to 5.19.1 for RUSTSEC-2026-0724. Only Linux builds use it, so Reixa for Windows was not affected.

## [0.5.0] - 2026-12-27

### Added

- Added the languages with their flags and their own names: one button opens the list, in Settings and in the corner of the licence page.
- Added the new version, when there is one, to the tray icon's tip and menu, for when the window is closed.
- Added a link to look for updates now on the licence page.

### Changed

- Changed the update check to run at every start and every hour, instead of once a day, and a quarter of an hour after one that fails.
- Changed the licence page to have the language as its only setting. Without a licence, updates are always looked for, and a skipped
  version is offered.
- Changed the list of languages to leave out "Like Windows" from the languages: Windows' language is used until one is chosen.

## [0.4.2] - 2026-12-25

### Fixed

- Fixed the installer closing, by force, any other program that had Reixa's file open at that moment, such as an antivirus or a
  backup. It asks Reixa to quit, also when another account's administrator installs it, and stops with nothing changed if it doesn't.
- Fixed Reixa offering to remove an all-users copy as old when it was as new as the user's own, or newer.
- Fixed a rule bringing in windows while its title was still being typed: it is saved when the box is left or Enter is pressed.
- Fixed a name typed for a layout or a grid going to another one when the next click opened, added or removed a layout or a grid.
- Fixed Undo taking out windows put in a grid since the change, and bringing back those taken out.
- Fixed Undo removing a layout added after the change it took back; adding a layout and choosing monitors are now undone too.
- Fixed Undo taking back several drags of the lines at once, or missing one.
- Fixed a grid still holding windows on a monitor that the layout leaves alone.
- Fixed a window dragged out of a grid being brought back by its rule after a visit to another virtual desktop, or after the shortcut
  for the next layout with only one layout.
- Fixed a window that had refused a small cell staying put when the cell was made bigger.
- Fixed the column a full grid adds being offered for merging, which made cells that overlap.
- Fixed a second grid being added over a monitor's own by a screen reader.
- Fixed the main window's buttons, layouts, monitors and cells not being reachable with the keyboard.
- Fixed the window becoming narrower than its open panels, and the licence page being cut off in a low window.
- Fixed Settings not saying that a change couldn't be saved.
- Fixed the choice for an empty cell staying in the old language after changing it.
- Fixed a trial copy (`REIXA_DATA`) adding itself to the programs that start with Windows.

## [0.4.1] - 2026-12-25

### Security

- Fixed the administrator's part of an all-users update working in the user's own folders, where another of the user's programs
  could have misused its rights. It now keeps its files, the installer's temporary ones included, in Reixa's own folder, writes only
  what it has checked, and changes nothing in the user's. Updating from 0.4.0 or older still goes through the old version's part once;
  installing the new version by hand avoids it.

### Changed

- Changed an all-users update to ask for administrator permission before Reixa closes, so a no leaves it open as it was.
- Changed an all-users copy to always update with administrator permission, even where the user may write to its folder.

### Fixed

- Fixed the installer and the uninstaller not noticing a Reixa open in another person's session: they now stop and say so.
- Fixed a portable copy taking the note of an installed copy's update as its own, and saying that its installer had stopped.
- Fixed Reixa saying that an update's installer had stopped while it was still running with another account's rights.
- Fixed an update starting while the installer of an earlier one was still running, which could break it: it is refused, and Reixa
  says why.
- Fixed an update waiting behind an error box of Windows' when administrator permission is refused by a rule of the computer: Reixa
  now says so itself.
- Fixed Reixa opening as the administrator after an update approved with another account's password: it stays closed, and the
  user opens it. The same when Windows can't say whose session it is.
- Fixed an update taking a copy installed for one user as one for all users on a computer that has both: the installer is now
  told which copy it updates.

## [0.4.0] - 2026-12-24

### Changed

- Changed the installer to propose installing for all users, which needs administrator permission; installing only for one
  user is still offered. A copy already installed keeps the way it was installed when it updates.

### Fixed

- Fixed an all-users copy replacing only its program when it updates: it now runs the installer, as a copy for one user does,
  so the shortcuts and the uninstaller are renewed too.
- Fixed Reixa staying closed after a no to the administrator prompt of an update: it opens again and says why.
- Fixed the uninstaller leaving behind the installer an all-users update had run, when Windows had not restarted since.

## [0.3.0] - 2026-12-24

### Added

- Added a way to swap windows: with Ctrl held as well as the drag key (Shift when the drag key is Ctrl or Alt), a window dropped
  on a taken cell changes places with the one in front there, and the cells light up orange instead of blue. A window that had
  no cell sends that one to a free cell; in a full grid it stays underneath. The same key swaps in Reixa's picture.

### Fixed

- Fixed a rule taking back, after a restart, an undo or a change of layout, a window that had been put in another grid.

## [0.2.1] - 2026-12-24

### Changed

- Changed the user guide to say what merging cells does with their windows and how to get rid of an extra column, and the
  development guide to name the `b3sum` version a release needs.

### Fixed

- Fixed Windows' list of apps still showing the old version after an update of a copy installed for all users that was
  running as administrator.
- Fixed the cells not lighting up during a drag when Windows shows only the outline of a dragged window, as over a remote
  desktop.
- Fixed a window dragged in Reixa's picture onto a taken cell, which still changed places with the one there instead of
  settling on top of it.
- Fixed a full grid growing a column again when it was given fewer columns or rows, or when taken cells were merged: the
  windows of the cells that go settle in a free cell, or on top of the ones in the nearest.

## [0.2.0] - 2026-12-24

### Changed

- Changed what a drop on a taken cell does: the window settles on top of the one there, which stays in the cell. No window
  moves to another cell and a full grid no longer grows a column for it. Reixa's picture shows the top window and how many
  are underneath, and stacked windows are held again after a restart.
- Changed the checks to run on the PC before each push; GitHub runs them only for pull requests and by hand.

### Fixed

- Fixed the release workflow, which stopped before making the draft because it also collected the checks' screenshots.

## [0.1.0] - 2026-12-23

### Added

- Added grids of rows and columns with cells that can be resized and merged, on the monitors the user picks.
- Added the engine that keeps each window in its cell, swaps two windows when one is dropped on the other, and holds
  the same windows again after a restart. A window dragged out without the key leaves the grid.
- Added optional rules that bring windows into a grid by program, title or what runs inside them.
- Added the window with a picture of the monitors, where grids are made, lines dragged, cells merged and windows moved.
  Both side panels fold away, and monitors can be left out of the picture.
- Added the tray icon: Reixa starts with Windows without a window, and a click opens it.
- Added dropping any window into a cell: holding Shift, Ctrl or Alt (as chosen) while dragging lights up the cells on
  the screen; without the key a window can be put anywhere.
- Added layouts to switch between, undo, and global shortcuts to pause, change layout and move to the next cell.
- Added light and dark looks, in English and Galician.
- Added choosing the window of a cell: a click on the cell lists the open windows.
- Added emptying a grid: its windows stay where they are but are no longer held.
- Added moving a grid to another monitor with its windows; two grids swap monitors.
- Added saving a name when its box is left with a click elsewhere, and Escape to cancel.
- Added the logo: a stained glass window whose uneven panes share one sun.
- Added an animated logo in which a day passes: a bright midday, sunset, a night in which the panes slide away and back,
  and sunrise; still for readers who ask for less motion.
- Added an About section beside the settings, also reachable from the tray: the living logo, version, author, Breren and
  the licence, with those of every library in the same place.
- Added the living logo to a layout that has no grid yet. It stays still when animations are off in Windows.
- Added a small map of the monitors: each stands where it does on the desk, and a click uses it or leaves it alone.
- Added an updater: Reixa looks for a new version once a day, checks its signature and installs it when asked.
- Added the licence key: Reixa asks for one on its first start, confirms it once a day and works for 30 days without
  internet. Without a valid licence it holds no windows; Settings and updates still work.
- Added an installer in English and Galician, which asks a running Reixa to quit before it replaces it, and a portable
  version.
- Added a log file, `reixa.log`, beside the layouts.
- Added a user guide, a development guide and the design decisions.

### Changed

- Moved the layouts to `%APPDATA%\Breren\reixa`; the ones in the old folder are brought over at the first start.
- Changed the license to PBL v2.1.

### Fixed

- Fixed a failed save showing the system's own words instead of a sentence in the chosen language, and filling the log.
- Fixed the lit cells staying on the screen when a program ended while its window was being dragged.
- Fixed the window mixing light and dark when Windows is in dark mode, and the language being set before the window
  existed.
