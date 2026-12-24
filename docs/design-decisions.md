<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:48:24.467667
+ Revised: 	2026/12/24 18:42:01.596956
-->

# Design decisions

[README](../README.md) · [User guide](user-guide.md) · [Development guide](development.md) · **Design decisions**

## 1. One crate per part, by layer

`app → ui → model → platform`, enforced by the crates' dependencies. Slint compiles one set of screens per program, so every `.slint` file is in
`ui/shared`. Two deviations: `model/update` uses `platform/desktop` and `platform/network`, as the updater's rules are about files and requests; and the
wiring of the main window is in `app/reixa`, because all of it changes the one saved document.

## 2. Windows join only when asked

Reixa first put matching windows in cells by itself, and people found their windows taken. Now a window joins when it is dropped with a key held, picked
from a cell's list, or matched by a rule. A drag without the key takes it out.

A window dropped on a taken cell settles on top and nothing else moves. Before 0.2.0 the other window went to its old cell or a free one, and a full
grid grew a column for it, which moved windows the user hadn't touched. What a full grid does now only concerns windows a rule brings. The windows of
cells that are merged or taken away go to a free cell or stack too.

Changing places is still there for who asks for it, with a second key held at the drop. It never grows the grid either: with no old cell to give and no
free one, the window there stays underneath. The second key is Ctrl, or Shift when the drag key is
Ctrl or Alt (AltGr counts as Ctrl and Alt together), so it needs no setting of its own.

## 3. A thread owns the document

The keeper's thread holds the saved layouts and moves windows. Everything else sends it orders, so a slow window never blocks the interface. It looks
every 700 ms as well as on events, because Windows doesn't report every change.

## 4. Hidden by default

Reixa starts with Windows and closing its window hides it. Its work is in the background, and the window is only for changing it.

## 5. The updater

A release is offered only when both proofs exist: a BLAKE3 checksum and an Ed25519 signature in minisign's format that names the version, the file and the
checksum. The signature is checked before the download starts and again over the bytes that came. GitHub and GitLab are both asked, so one of them can't hide a
release. An installed copy updates through its installer, so shortcuts and uninstaller stay right; a portable copy replaces itself.

The installer proposes all users. Each update then asks for administrator permission, which an installation for one user, still offered, never needs.
An all-users copy runs its installer through an administrator's run of Reixa, which checks the installer again first. After a no to the prompt Reixa opens
again as it was.

The updater's settings are in a file of their own: they change on the interface's thread, and the layouts belong to the keeper's.

Known limits: no Windows code signature, no way back to an older version, and an all-users copy comes back with its window open after an update.

## 6. The licence

Reixa uses Clavren's client. Without a valid licence the keeper holds nothing, while Settings and updates still work, so that a copy can always be repaired.

Reixa connects directly; it has no proxy setting.

## 7. Pictures without a baseline

The tests draw every screen and check that the states differ, but don't compare them with saved pictures: letters are smoothed differently on each computer. The
pictures are looked at by a person.
