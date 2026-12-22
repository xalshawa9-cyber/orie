# Orie parity with Oriel

Status: `todo`, `partial`, `done` (tested on Windows), `no`. Mark `done` only after a test on Windows.

Spec: README.md, studio/, src/main. The command names are the `handle(...)` calls in src/main; the interface sends them over the bridge.

## Not possible or left out

| Feature | Why |
|---|---|
| Chrome extensions, Web Store (`ext.*`) | left out by choice |
| Back/forward history of a woken or restored tab | WebView2 has no API to put navigation history back |

## Risks to prove first

- A transparent overlay WebView2 over a page, with clicks outside it reaching the page.
- The Solid interface running unchanged on the bridge in `rust/ui/bridge.js`.

## Already in Orie

| Item | Status |
|---|---|
| Native window, one page, address box (temporary, to be replaced by Oriel's interface) | partial |
| x64 per-user installer beside Oriel, built by GitHub Actions | partial |
| Bridge protocol (`rust/src/bridge.rs`, `rust/ui/bridge.js`), not yet wired into the window | partial |

## 1. Window and frame

| Feature | Status |
|---|---|
| Own frameless window, Snap, resize, full screen | todo |
| Column of tabs or strip across the top; fold and peek | todo |
| Overlay that floats over pages | todo |

Commands:

- [ ] `window.`: close, closeByKey, focusPage, fullScreen, hollow, maximize, menu, minimize, moveDrag, new, resizeDrag, room, startDrag, startResize
- [ ] `menu.`: close, open, pick
- [ ] `layout.`: slots
- [ ] `overlay.`: region
- [ ] `sidebar.`: fold, resize, toggle

## 2. Tabs and address field

| Feature | Status |
|---|---|
| Tabs, reopen, switcher, context menus | todo |
| Address field with history and tab completion, search engines | todo |
| Find in page, keyboard shortcuts, links from other apps, small windows | todo |

Commands:

- [ ] `tab.`: back, blank, carryKeys, close, closeBelow, closeFront, closeMany, closeOthers, duplicate, forward, go, group, keepAwake, little, media, menu, move, mute, new, newPrivate, nth, open, pick, pin, pinRow, putToSleep, reload, rename, reopen, reopenGhost, select, sleep, step, stop, switch, switchEnd, toSpace, tryAgain, unpin
- [ ] `field.`: clip, close, commit, edit, editTab, escape, focusUI, focused, input, line, lineAnchor, lineBlur, lock, menuUp, move, open, pasteGo, shiftSubmit, submit, summon, tab, tabAnchor, tabBlur, tabCancel, tabCommit, tabMove, tabTake, tabType, take, type, unchip
- [ ] `find.`: close, input, menu, open, options, step
- [ ] `link.`: arrive, cancel, choose
- [ ] `internal.`: open, state
- [ ] `ctx.`: close, copy, copyImage, edit, emoji, extension, open, page, save, search, spell

## 3. Pins, spaces, session

| Feature | Status |
|---|---|
| Pins and pin folders | todo |
| Spaces, space colours, groups | todo |
| Session restore with tabs unloaded, archive | todo |

Commands:

- [ ] `pin.`: commandClick, folder, home, letter, listed, move, open, rehome, remove, share
- [ ] `pinFolder.`: delete, fold, move, new, rename
- [ ] `space.`: colour, create, delete, gradient, icon, new, order, rename, select, step, strength
- [ ] `spaces.`: export, route
- [ ] `group.`: close, colour, fold, foldAll, new, newTab, rename, toSpace, ungroup
- [ ] `archive.`: clear, list, remove, reopen

## 4. Settings and themes

| Feature | Status |
|---|---|
| All settings screens | todo |
| Light/dark, themes, home background | todo |
| Default browser registration | todo |

Commands:

- [ ] `settings.`: do, open, recordKeys, set, shortcutClear, shortcutKey, shortcutReset, shortcutResetAll, shortcuts, values
- [ ] `prefs.`: set
- [ ] `themes.`: choose, facts, forget, picture
- [ ] `app.`: passwords, quit, settings
- [ ] `star.`: coffee, fit, later, open

## 5. History, bookmarks, downloads

| Feature | Status |
|---|---|
| History | todo |
| Bookmarks, bar and folders | todo |
| Downloads panel and page | todo |

Commands:

- [ ] `history.`: archive, clear, clearData, forget, list, show
- [ ] `bookmark.`: add, answer, ask, askClose, edit, folder, folders, home, list, menu, move, moveTo, pick, place, popover, popoverClose, popoverFold, remove, rename, toggle
- [ ] `bookmarks.`: add
- [ ] `data.`: icon
- [ ] `download.`: cancel, clear, copy, drag, folder, list, open, pause, remove, resume, retry, reveal
- [ ] `downloads.`: fit, hide, page, show

## 6. Blocking, privacy, tab sleep

| Feature | Status |
|---|---|
| Ad and tracker blocking (adblock crate, gated before first request) | todo |
| HTTPS first, click-tracker removal, Global Privacy Control | todo |
| Site permissions, private tabs, hide elements, tab sleep | todo |

Commands:

- [ ] `permission.`: answer, forget, list, set, usbList, usbRemove
- [ ] `usb.`: answer
- [ ] `panel.`: site, siteClose, siteToTab
- [ ] `hide.`: barSize, close, element, focus, peek, restore, restoreAll, unpeek

## 7. Page tools

| Feature | Status |
|---|---|
| Split view, peek, reading mode | todo |
| Floating video, page capture, site styles, zoom | todo |

Commands:

- [ ] `view.`: capture, developerMode, float, hidden, hide, inspector, reader, sidePanel, style, zoom
- [ ] `split.`: dropHint, focus, pair, resize, separate, swap, toggle
- [ ] `pages.`: nofloat
- [ ] `page.`: data, translate, untranslate

## 8. Passwords, import, sync, translation, updates

| Feature | Status |
|---|---|
| Password vault (DPAPI, Windows Hello), filling, passkeys | todo |
| Import from other browsers and read-only from Oriel | todo |
| Folder sync, on-device translation, updates | todo |

Commands:

- [ ] `passwords.`: add, copy, edit, forgetNever, list, remove, removeAll, reveal
- [ ] `fill.`: dismiss, pick
- [ ] `save.`: answer
- [ ] `import.`: close, consent, export, exportStop, file, how, open, option, pick, profile, run, trashFile
- [ ] `translate.`: menu, menuClose, menuLanguages
- [ ] `update.`: check, dismiss, install, notes, now, relaunch, state
