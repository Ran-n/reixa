<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:15.000557
+ Revised: 	2026/12/23 22:16:51.156513
-->

# Changelog

All notable changes to Reixa. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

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
- Changed the list of monitors into a small map: each stands where it does on the desk, and a click uses it or leaves it
  alone.

### Changed

- Changed the license to PBL v2.1.
