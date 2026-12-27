<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:48:24.937050
+ Revised: 	2026/12/27 01:44:14.403995
-->

# Reixa user guide

[README](../README.md) · **User guide** · [Development guide](development.md) · [Design decisions](design-decisions.md)

What each part of Reixa does. New here? Read the first two sections. Something not working? Go to [Troubleshooting](#troubleshooting).

**Contents:** [The first start](#the-first-start) · [Grids](#grids) · [Putting windows in cells](#putting-windows-in-cells) · [Rules](#rules) · [Layouts](#layouts) · [The tray](#the-tray) · [Settings](#settings) · [Updates](#updates) · [Your licence](#your-licence) · [Your files](#your-files) · [Troubleshooting](#troubleshooting) · [Help](#help)

## The first start

Enter your licence key and press **Activate**. **How to get a key** opens the page that explains it. After that Reixa starts with
Windows, without a window: open it from its icon beside the clock. Closing the window only hides it; **Quit** in the icon's menu ends it.

## Grids

The middle of the window shows your monitors as they stand on your desk.

- **Click a monitor** to give it a grid. It starts as one cell.
- **Rows and Columns**, on the right, divide it.
- **Drag a line** between cells to change their sizes.
- **Merge cells:** click one, Shift-click another, then **Merge the chosen cells**. Their windows end up on top of each other.
- **On monitor** moves the grid, with its windows, to another monitor. If that one has a grid, they change places.
- **Empty grid** lets every window go; **Remove grid** removes the grid too.

The small map on the left chooses which monitors a layout uses. The others are never touched. A grid on one of those lets its windows be until you
use the monitor again.

**Undo** takes back changes to your layouts and grids, not which windows you put in or took out since.

Everything here works from the keyboard too: `Tab` goes from one thing to the next, and `Enter` or `Space` clicks it. `Shift+Space` on a
second cell chooses both, to merge them.

## Putting windows in cells

- **On your screen,** hold **Shift** while you drag a window. The cells light up; drop it on one. On a cell that is taken, the window settles on top of the one there; no other window moves.
- **To swap two windows,** hold **Ctrl** as well when you drop. The cells turn orange, and the window there takes the old cell of the one you dropped. If that one had no cell, the window there goes to a free one; in a full grid it stays underneath. If your drag key is Ctrl or Alt, the second key is Shift.
- **In Reixa,** click a cell and choose one of the open windows, or drag a name to another cell, with the same second key held to swap. **Empty** takes its window out, the top one first. `(+1)` before a name means one more window is underneath.
- **To take a window out,** drag it away without the key.

Reixa never moves a window while you hold it, never takes the keyboard from the one you are using, and leaves minimised and
maximised windows alone. After a restart it holds the same open windows again.

## Rules

Under **More options**, a rule brings windows into a grid by itself: by program, by words in the title, or by a program running
inside the window, such as a command in a terminal. Without a rule nothing joins by itself. The same place says what happens
to a window a rule brings when the grid is full: add a column, leave the window alone, or stack it.

## Layouts

A layout is a set of grids. **New layout** adds one; its name is changed in the box at the top. Only one is in force at a time.

## The tray

The icon's menu opens Reixa, pauses it, changes the layout and quits. While Reixa is paused, windows move freely.

## Settings

| Setting | What it does |
|---|---|
| Start with Windows | Starts Reixa, hidden, when you sign in |
| Key that shows the cells | Shift, Ctrl, Alt, or none |
| Appearance | Light, dark, or like Windows |
| Language | English or Galician. Until you choose, the one of Windows |
| Keyboard shortcuts | Pause (`Ctrl+Alt+P`), next layout (`Ctrl+Alt+L`), next cell (`Ctrl+Alt+N`). Empty turns one off. Next cell changes places with the window there |

Changes are saved as you make them.

## Updates

Reixa looks for a new version each time it starts and every hour while it is open. It shows a bar when there is one, and its tray icon says so too.

- **Update and restart** downloads it, checks its signature, installs it and opens Reixa again. When Reixa is installed for all users, Windows asks for administrator permission first; if you say no, Reixa stays open as it was. If someone else's password was used, Reixa doesn't open again by itself: open it from the Start menu.
- **Skip this version** stays quiet until a newer one. **Stop skipping**, in Settings, undoes it.
- **Check now** and **Check for updates automatically** are in Settings.

## Your licence

One key works on one computer. Reixa confirms it once a day and works for 30 days without internet; **Settings › Licence** says until
when. Without a valid licence Reixa holds no windows. The language and updates still work on that page.

## Your files

| File in `%APPDATA%\Breren\reixa` | What it holds |
|---|---|
| `reixa.json` | Layouts and settings, with the titles of the windows in your grids |
| `updates.json` | The update settings |
| `licence.dat` | The licence, encrypted for your Windows account |
| `reixa.log` | What Reixa did and what failed |

Uninstalling leaves them. Delete the folder to remove everything.

## Troubleshooting

| What you see | What to do |
|---|---|
| A window won't stay in its cell | It may run as administrator, which Windows doesn't let Reixa move. Start it without administrator rights |
| A window is bigger than its cell | Some programs refuse to be smaller than a size of their own. Make the cell bigger or merge two |
| The cells don't light up | Hold the key chosen in Settings, and check that Reixa isn't paused |
| A grid has a column too many | A rule brought more windows than cells. Drag that column's windows to other cells or out of the grid, and it goes |
| A shortcut does nothing | Settings names the ones another program already uses |
| The layouts are gone | A damaged file is kept beside the new one as `reixa.damaged.json` |
| The update didn't install | The bar says why. You can download it by hand from the [release page](https://github.com/Ran-n/reixa/releases/latest) |

## Help

Open an issue on [GitHub](https://github.com/Ran-n/reixa/issues) or [GitLab](https://gitlab.com/Ran-n/reixa/-/issues), with `reixa.log`. It can name folders, and so your Windows user name: look at it first.
