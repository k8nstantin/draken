# Draken

**The Mac terminal for working with a team of AI agents.** Run them side by side in one window, see at once which one needs you, and keep a record of every session.

![A film of Draken: seven terminals with agents turn on its drum, one glows red and needs an answer, a click goes there, a whole team comes back from the drum and goes out of sight again, and the history opens](docs/pictures/film.gif)

*[Watch it large](https://github.com/k8nstantin/draken/releases/tag/v0.2.0), 23 seconds. Draken draws it itself; the programs in it are made up.*

## Why use it

- **The whole team in one window.** One agent writes, one reviews, one runs the tests, side by side. No more hunting through tabs.
- **You see who needs you.** Every agent has a small face at the top, and it calls when it waits for you.
- **Every session can be kept**, from the first line on, as plain text you can read and search later. Draken asks before one closes.
- **It stays out of the way.** The glass is see-through, and you move a window by holding it anywhere.

Draken runs the agents you already have: anything that works in a terminal. It does not come with one of its own.

[What it can do](#what-it-can-do) · [Install](#install) · [Connect your agents](#connect-your-agents) · [Keys](#keys) · [Settings](#settings) · [Releases](https://github.com/k8nstantin/draken/releases)

## What it can do

### Agents

![A terminal with a split at each side, in one window: agent 1 builds, agent 2 reviews and waits for an answer, and the tests run beside them](docs/pictures/splits.png)

*Agent 1 builds. Agent 2 reviews and has a question: see the `!` at its face in the bar. The tests run beside them.*

- **Faces that tell how it goes.** Every agent you [connect](#connect-your-agents) shows when it is working, when it is done and when it is waiting for you.
- **It calls you.** When an agent needs you, the bar of its split lights up. If you do not see that split, the bar of the one you are in says who calls and where, and one click goes there. If you are in another app, the Dock icon bounces and you get a Mac notification that says which terminal it is.
- **`⇧ ↩` starts a new line** in the prompt of an agent instead of sending it.
- **Drop a file or a folder on it**, or several at once. The path is written into the prompt, so an agent can open the picture, the PDF or the log you mean. Nothing is sent before you press Return.

### Sessions

- **Nothing scrolls away.** Each terminal keeps its text from the first line on, up to 2 GB, or with no limit if you like.
- **Nothing is lost by closing.** Draken asks whether to save the text, for one terminal or for all of them at once. `⌘ S` saves it at any time.
- **One plain file for each session**, in a folder for the day: `~/draken/2026-12-24/01a2a83e-87c0-7a41-9d52-3f8e6b1c0a77_shop.txt`. The name begins with the session's own id, so the files of a day stand in the order in which the sessions opened, and it never has a space in it. What you do not save is gone when the terminal closes.
- **See what is kept.** "See history" in the menu lists the folder and its days, the newest first, each with the number of its files and its size. A click on a day opens it in the Finder.
- **Kept for as long as you say.** Draken deletes no saved text unless you give the history a time: `history_ttl = "30 days"`, or `"12 hours"`. Then it looks through the folder when it starts and once an hour after that, and deletes for good the texts that are older. The text of a terminal that still runs stays, and so does every file that is not Draken's.

![The question on quitting: save the text of all terminals before they close, throw it away, or keep it open](docs/pictures/save.png)

### Windows and splits

- **A terminal and its splits are a cluster of work.** Split up, down, left or right with `⌘ ⇧` and an arrow. The new split is as large as the one it comes from, starts in the same folder and has the same look, and nothing that is there gets smaller. Where no terminal stands there is nothing: you see and click what is behind.
- **Virtual splits.** `⌘ B` puts a new terminal in front of a split. The one that was there runs on behind it, and the bar says `1 of 2`.
- **The drum.** Hold `⌘` and roll over a split: live pictures of all that run at that place turn like a cylinder. Over the main terminal they are all your terminals, on every screen and virtual ones too, each with its whole cluster. The last one comes first, so one step is the way back. Let go of `⌘` or click a picture to take it. `Esc` leaves all as it was. `⌘ +` and `⌘ -` size the drum while it is open. There is one size for every drum, and Draken keeps it.
- **Draken is the drum.** Draken starts with it, `⌘ ⇧ D` calls it from any terminal, and so does a click on its icon in the Dock, with terminals displayed or with all of them hidden. It flies in and stops with Draken itself in front: its octopus, a phrase of Sun Tzu, and how many terminals and splits you have and how many of them are virtual. The phrase is the one of the day when Draken starts, and every turn of the drum brings the next of fourteen. Behind the front are your terminals, each with its whole cluster in its real shape, and where there are fewer than six, empty outlines take the places that are left. Roll with the wheel, with `↑` and `↓`, or with the round buttons beside it. A bar at its foot says what you can do. `↩` or a click takes a terminal: a virtual one comes back where it stood and hides no other, and one that is displayed comes to the front. `↩` or a click on an outline, and `⌘ T` anywhere, make a new one. A right click on a picture, on the front or on an outline opens [the menu](#the-look): what you choose is done to the terminal of that picture, and the drum stays. Drag the drum with the mouse, size it with `⌘ +` and `⌘ -`, make the dark behind it more solid or clearer with `⌘ [` and `⌘ ]`, and leave it with `Esc`. It stays while you work in another app. If you would rather begin with a terminal, set `start = "terminal"`.

![The drum of Draken: Draken itself in front with its octopus, the phrase of the day and the count of terminals, arrows on both sides, below it a terminal with its cluster and above it an empty outline](docs/pictures/drum.png)

- **Larger than the screen.** Then the view slides to the split you select, and a small map in the corner shows the rest. Click in it to go there.
- **Close a split, and the next in line steps in.** Close the main terminal, and its whole cluster goes, after one question.
- **One split fills the window** with `⌘ ⇧ ↩`, and goes back the same way. The others go on working.
- **Show one terminal, or several on all your screens.** `⌘ T` makes a new one here, `⌘ N` in a window of its own. Take one in the drum that another window shows, and the two trade places.
- **Make virtual what you do not look at.** "Make virtual" in the menu, or `⌘ ⇧ M`, puts what you point at out of sight, and everything in it runs on. A terminal goes with all its splits and stays on the drum, which brings back the one you take; the yellow button does the same. A split goes alone and whole: the one behind it steps forward, or its place is gone and the window is as large as what is left. It comes back from its own terminal: "Split" in the menu of that terminal, or of its picture on the drum, lists its virtual splits by name, and a click brings one back where it stood. "Make virtual all" in the menu does it for every terminal of every window at once, and the drum remains. When all are hidden, a click on the Draken icon in the Dock brings the drum too.
- **Close all at once.** "Close all" in the menu asks once whether to save the text, closes every terminal of every window, and leaves you with the drum.
- **Resize without aiming.** Every window has a wide edge. It lights up when the mouse is on it, and the pointer turns into large arrows: press and pull, at any side or corner. All terminals of a cluster change alike, so that they stay equally large. How wide the edge is, you say in the settings.
- **Move from anywhere.** Hold the mouse still on a window for half a second. The pointer turns into a hand and the window moves.
- **You always know where you are typing.** A glowing border runs around the split you are in. Scroll in any other one without leaving it.

### On your phones and tablets

![The app for Android: the drum with an agent that asks and its two answers, the open terminal with the same answers as keys, the disc with the arrows, and the same terminal on a tablet in landscape](docs/pictures/phone/app.png)

*A phone and a tablet in the same terminal at once. Both can answer; the question gets one answer.*

- **Control remotely.** The last line of the menu spins the drum to a new QR code. Scan it with the camera of your phone or tablet: the first time it gives you the app, and then it connects it. Every device gets a code of its own, and up to sixteen are in at once. The menu lists them by name, says which are connected and removes one or all.
- **The same drum.** What needs you comes first, with its question and its answers as buttons. After an answer you have four seconds to take it back, and the drum goes on to the next one.
- **Speak or touch.** Hold the large key and talk: your words stand there before they are sent, and "yes" or "next" does what it says. The keys above it change with the moment: the choices of a question, Stop while it works, the last commands in a shell. The disc has the arrows, Enter, Esc and Tab, and the keyboard is there too.
- **It is the terminal of your Mac.** What you type on the phone stands in it, runs in it and is in its saved text. Two devices in one terminal see it at the size of the smaller one, and their lines never mix.
- **Your finger once.** The app asks for it when you open it, and not again until you close it.
- **Kept safe.** Draken listens only in your own network and only while a device is paired and wireless is on. All of it is encrypted, a device takes no other Mac than the one whose code it scanned, and its key never leaves it. Nothing goes through a server.
- **What it cannot do.** It works at home, in the Wi-Fi of your Mac, and not from elsewhere. It needs Android 11 and a strong finger or face; a tablet without one cannot be paired. When the Mac sleeps it is not there, and the app says so. Speaking needs a phone that can write down speech by itself; Draken sends your voice nowhere.

### See-through glass

- **Watch one agent while you work with another.** Make the window as clear as you like and follow what happens behind it.
- **Click through it.** Click a letter that shows through, or hold `⌘` and click anywhere on a Draken window behind, and it comes to the front. "Click through" in the menu of the right click turns that off.

![A see-through window in front of another one, whose text shows through](docs/pictures/see-through.png)

### The look

- **Each split is its own.** Large letters for the agent you talk to, small ones for the logs, and a color for each.
- **Nine palettes.** Draken, Solarized Dark, Solarized Light, Dracula, Nord, Gruvbox Dark, One Dark, Tokyo Night and Monokai. A palette brings its background, its letters and the 16 basic colors that programs use. Choose one in the menu or in the settings panel: it dresses that terminal with all its splits, and a new tab or split of it takes it over. The glow comes from the letters alone, so each palette keeps the very ground it was made with. `palette` in the settings file is the one Draken starts with.
- **Everything is a right click away.** One plain list, grey and the same on every terminal and in the drum, whatever colours the terminal wears: new window, split, make virtual, click through, copy, paste, save, palette, color, new tab, settings, close, make virtual all, close all and the history. What cannot work where you clicked is grey.
- **One monster.** The octopus sits at the prompt and at the top of every split, and it shows how the agent in it is doing.
- **As calm or as wild as you like.** The rain, the glow and the fire can be turned down or off.

![The menu of the right click](docs/pictures/menu.png)

## Install

You need macOS 15 or later, Apple's command line tools (`xcode-select --install`) and [rustup](https://rustup.rs), which fetches the right version of Rust by itself. Draken is built and tested on a Mac with an Apple chip.

```sh
git clone https://github.com/k8nstantin/draken.git
cd draken
macos/bundle.sh
```

This builds `Draken.app` and puts it into the `Applications` folder of your home. Drag it to the Dock if you like.

## Connect your agents

**Claude Code:** this prints the hooks to put into its settings. From then on it tells Draken by itself when it is working, done or waiting for you.

```sh
~/Applications/Draken.app/Contents/MacOS/draken agent-hooks
```

**Any other agent or script** can say the same with one command, inside Draken. The word is `working`, `done`, `needs-you`, `failed` or `ready`.

```sh
~/Applications/Draken.app/Contents/MacOS/draken tell needs-you
```

## Keys

| Windows and splits | |
|---|---|
| `⌘ ⇧ ↑` `↓` `←` `→` | split in that direction |
| `⌘ D` | split to the right |
| `⌘ B` | new virtual split in front of this one |
| `⌘` wheel | the drum: turn through what runs under the mouse |
| `⌘ J` | the drum at this split; press `J` again to go on |
| `⌘ ⇧ J` | the drum of all terminals, on every screen and virtual ones too |
| `⌘ N` in the drum | show that terminal in a window of its own |
| `⌘ ⇧ D` | the drum of Draken: Draken itself in front, and every terminal behind it |
| `↩` or a click in the drum of Draken | take that terminal: a virtual one comes back where it stood, a displayed one comes to the front |
| `⌘ T` in the drum of Draken | new tab: a new terminal in this window |
| right click in a drum | the menu, for the terminal of that picture |
| `⌘ [` `⌘ ]` in a drum | the dark behind the drum more solid, clearer |
| `⌘ ⇧ M` | make virtual: the selected split alone, or the terminal with its splits |
| click on the Dock icon | the drum of Draken comes: in the window that has the keys, or on the screen where the mouse is while all are hidden |
| `⌘ ⌥ ↑` `↓` `←` `→` | select the split in that direction; a click does too |
| `⌘ ⇧ ↩` | let the selected split fill the window, and back |
| `⌘ T` | new tab: a new terminal in this window |
| `⌘ 1` to `⌘ 9` | bring that terminal to the front |
| `⌘ ⌥ ↓` | without splits: dissolve to the next terminal of the stack |
| `⌘ N` | new window |
| `` ⌘ ` `` | next window |
| `⌘ ↩` | full screen, and back |
| `⌘ W` | close this split, or the main terminal with its cluster |
| `⌘ H` `⌘ Q` | hide Draken, quit it |

| Mouse | |
|---|---|
| press on the edge, then drag | resize the window, and all splits in it alike |
| hold still, then drag | move the window from anywhere |
| drag right away | mark text; hold `⇧` if you want to rest first |
| `⌘` click | bring the Draken window behind the mouse to the front |
| right click | the menu |
| `⌘ ⌥` wheel | dissolve the terminal in front, as far as you turn |

| Text | |
|---|---|
| `⌘ C` `⌘ V` | copy, paste |
| `⌘ S` | save the text of this terminal |
| `⌘ K` | forget the old lines |
| `⌘ +` `⌘ -` | larger, smaller letters in this split; while the drum is open, a larger or smaller drum |
| `⌘ ⇧ F` | next font |

| Look | |
|---|---|
| `⌘ [` `⌘ ]` | background darker, clearer |
| `⌘ G` | background solid, or see-through again |
| `⌘ ⌥ [` `⌘ ⌥ ]` | letters fainter, stronger |
| `⌘ ⇧ G` | letters full, or faint again |
| `⌘ {` `⌘ }` | less glow, more glow |
| `⌘ L` `⌘ ⇧ L` | next color of the letters, of the background |
| `⌘ R` | rain on or off |
| `⌘ E` | next level of effects |
| `⌘ 0` | back to the look of the settings file |
| `⌘ ,` | settings |

## Settings

`⌘ ,` opens every setting in one panel:

![The settings panel with its eight tabs](docs/pictures/settings.png)

That is enough for most. If you would rather write them down, copy [`config.example.toml`](config.example.toml) to `~/.config/draken/config.toml`. Most changes show within a second; the file says which ones need a new terminal or a restart.

The octopus at the prompt shows up in zsh when your prompt is the one macOS ships with. If you made your own prompt, Draken leaves it alone. The rain, the glow and the octopus can all be turned down or changed in the settings.

## Working on it

```sh
cargo test --locked --workspace --all-features
```

`tools/qa/run.py` tries Draken as you would: 16 real windows with some 160 terminals: the drum of Draken from its start, the ways from it to a terminal and back to the drum, clusters, the drums of the terminals, hiding and bringing back, typing, clicking, moving, resizing, saving and quitting. It takes about 16 minutes. What it tries is in [`specs/qa.xml`](specs/qa.xml). It works on a copy with a home folder of its own, and your keys and your mouse stay yours while it runs, as long as you do not click its windows.

`tools/pictures/draw.py` draws the pictures of this page again, and `tools/pictures/film.py` the film. Draken draws them itself, from a made-up session.

The code follows the rules in [`rules/code.xml`](rules/code.xml), and `tools/rules.py check` finds what breaks them (it needs Python 3.10 or later). Every feature began as a spec in [`specs`](specs) and was checked against the rules in [`reviews`](reviews). If you open the folder in Claude Code, a hook holds the agent to the same rules.

Issues and pull requests are welcome.

## License

Copyright 2026 Constantin Alexander. Licensed under the [Apache License, Version 2.0](LICENSE).

Unless you say otherwise, anything you contribute is under the same license.
