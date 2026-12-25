# Draken

**The Mac terminal for working with a team of AI agents.** Roll the wheel and see all of them live, see at once which one needs you, and keep a record of every session.

![Three splits in one window: agent 1 builds, agent 2 reviews and waits for an answer, and the tests run beside them](docs/pictures/splits.png)

*Agent 1 builds. Agent 2 reviews and has a question: see the `!` at the top right. The tests run beside them.*

## Why use it

- **One roll of the wheel finds everything.** Hold `⌘` and roll: live pictures of all your terminals go by, each with its splits around it. Let go, and you are there.
- **The whole team in one window.** One agent writes, one reviews, one runs the tests, around one terminal. No more hunting through tabs.
- **You see who needs you.** Every agent has a small face at the top, and it calls when it waits for you.
- **Every session can be kept**, from the first line on, as plain text you can read and search later. Draken asks before one closes.
- **It stays out of the way.** The glass is see-through, and you move a window by holding it anywhere.

Draken runs the agents you already have: anything that works in a terminal. It does not come with one of its own.

[What it can do](#what-it-can-do) · [Install](#install) · [Connect your agents](#connect-your-agents) · [Keys](#keys) · [Settings](#settings) · [Releases](https://github.com/k8nstantin/draken/releases)

## What it can do

### The live preview

- **Hold `⌘` and roll the wheel on a terminal.** All your terminals come up, those of your other windows too, one above the other and the chosen one large in the middle. Each has its splits where they really stand.
- **They are live.** The pictures are the real screens in their own colors, and the text in them goes on while you look. One that needs you says so.
- **Let go of `⌘` or click a picture**, and that terminal comes up with all its splits as you left them. `Esc` leaves everything as it was.
- **Everything is in one place.** Open one new, empty terminal, roll, and all the others are there.
- **Roll on a split** and you go through the virtual ones of its side.

### Agents

- **Faces that tell how it goes.** Every agent you [connect](#connect-your-agents) shows when it is working, when it is done and when it is waiting for you.
- **It calls you.** When an agent in another split needs you, a `!` stands at its face, and the bar at the top lights up and says where it is. One click takes you there, also when it is out of sight. If you are in another app, the Dock icon bounces and you get a Mac notification that says which terminal it is.
- **`⇧ ↩` starts a new line** in the prompt of an agent instead of sending it.
- **Drop a file or a folder on it**, or several at once. The path is written into the prompt, so an agent can open the picture, the PDF or the log you mean. Nothing is sent before you press Return.

### Sessions

- **Nothing scrolls away.** Each terminal keeps its text from the first line on, up to 2 GB, or with no limit if you like.
- **Nothing is lost by closing.** Draken asks whether to save the text, for one terminal or for all of them at once. `⌘ S` saves it at any time.
- **One plain file for each session**, in a folder for the day: `~/draken/2026-12-24/01a2a83e-87c0-7a41-9d52-3f8e6b1c0a77_shop.txt`. The name begins with the session's own id, so the files of a day stand in the order in which the sessions opened, and it never has a space in it. Draken never deletes one. What you do not save is gone when the terminal closes.

![The question on quitting: save the text of all terminals before they close, throw it away, or keep it open](docs/pictures/save.png)

### Windows and splits

- **Splits on all four sides.** A terminal has as many as you want on its left, its right, above and below it, or none. Each new one stands further out. Pull the line between two to give one more room. A split starts in the folder of the one you are in.
- **Make a split virtual** with `⌘ B`: it goes out of sight and runs on, and the others get its room. Bring it back from the preview of its side. Nothing hides, shows or closes by itself.
- **One split fills the window** with `⌘ ⇧ ↩`, and goes back the same way. The others go on working.
- **More terminals** in one window with `⌘ T`, each with its own splits. Open as many windows as you need with `⌘ N`.
- **Resize without aiming.** Every window has a wide edge. It lights up when the mouse is on it, and the pointer turns into large arrows: press and pull, at any side or corner. The lines between splits work the same way. How wide the edge is, you say in the settings.
- **Move from anywhere.** Hold the mouse still on a window for half a second. The pointer turns into a hand and the window moves.
- **You always know where you are typing.** A glowing border runs around the split you are in. Scroll in any other one without leaving it.

### See-through glass

- **Watch one agent while you work with another.** Make the window as clear as you like and follow what happens behind it.
- **Click through it.** Click a letter that shows through, or hold `⌘` and click anywhere on a Draken window behind, and it comes to the front. "Click through" in the menu of the right click turns that off.

![A see-through window in front of another one, whose text shows through](docs/pictures/see-through.png)

### The look

- **Each split is its own.** Large letters for the agent you talk to, small ones for the logs, and a color and a monster for each.
- **Everything is a right click away:** colors, monsters, split, save, a new window.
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
| `⌘` wheel | the live preview: on a terminal all terminals, on a split the virtual ones of its side |
| `⌘ J` | the same with the keys; hold `⌘` and press `J` again to go on |
| `⌘ ⇧ J` | the preview of all terminals, also from a split |
| `⌘ ⇧ ←` `⌘ ⇧ →` `⌘ ⇧ ↑` `⌘ ⇧ ↓` | new split on that side |
| `⌘ D` | new split on the right |
| `⌘ B` | make this split virtual |
| `⌘ ⌥ ←` `⌘ ⌥ →` `⌘ ⌥ ↑` `⌘ ⌥ ↓` | go to the next split in that direction; a click does too |
| `⌘ ⇧ ↩` | let the selected split fill the window, and back |
| `⌘ T` | new terminal in this window |
| `⌘ 1` to `⌘ 9` | bring that terminal to the front |
| `⌘ ⌥ ↓` | in a terminal without splits: dissolve to the next one |
| `⌘ N` | new window |
| `` ⌘ ` `` | next window |
| `⌘ ↩` | full screen, and back |
| `⌘ W` | close this split, or the terminal with its splits |
| `⌘ H` `⌘ Q` | hide Draken, quit it |

| Mouse | |
|---|---|
| press on the edge, then drag | resize the window, or splits at the line between them |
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
| `⌘ +` `⌘ -` | larger, smaller letters in this split |
| `⌘ ⇧ F` | next font |

| Look | |
|---|---|
| `⌘ [` `⌘ ]` | background darker, clearer |
| `⌘ G` | background solid, or see-through again |
| `⌘ ⌥ [` `⌘ ⌥ ]` | letters fainter, stronger |
| `⌘ ⇧ G` | letters full, or faint again |
| `⌘ {` `⌘ }` | less glow, more glow |
| `⌘ L` `⌘ ⇧ L` | next color of the letters, of the background |
| `⌘ M` | next monster |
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

`tools/qa/run.py` tries Draken as you would: 15 real windows with some 150 terminals and splits, typing, clicking, scrolling, the preview, moving, resizing, saving and quitting. What it tries is in [`specs/qa.xml`](specs/qa.xml). It works on a copy with a home folder of its own, and your keys and your mouse stay yours while it runs.

`tools/pictures/draw.py` draws the pictures of this page again. Draken draws them itself, from a made-up session.

The code follows the rules in [`rules/code.xml`](rules/code.xml), and `tools/rules.py check` finds what breaks them (it needs Python 3.10 or later). Every feature began as a spec in [`specs`](specs) and was checked against the rules in [`reviews`](reviews). If you open the folder in Claude Code, a hook holds the agent to the same rules.

Issues and pull requests are welcome.

## License

Copyright 2026 Constantin Alexander. Licensed under the [Apache License, Version 2.0](LICENSE).

Unless you say otherwise, anything you contribute is under the same license.
