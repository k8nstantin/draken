# Draken

**The Mac terminal for working with a team of AI agents.** Run them side by side in one window, see at once which one needs you, and keep a record of every session.

![Three splits in one window: agent 1 builds, agent 2 reviews and waits for an answer, and the tests run beside them](docs/pictures/splits.png)

*Agent 1 builds. Agent 2 reviews and has a question: see the `!` at the top right. The tests run beside them.*

## Why use it

- **The whole team in one window.** Split the screen as often as you need: one agent writes, one reviews, one runs the tests. No more hunting through tabs.
- **You see who needs you.** Every agent you [connect](#connect-your-agents) has a small face at the top that shows when it is working and when it is waiting for you. If you are in another app, the Dock icon bounces and you get a Mac notification.
- **Every session is recorded.** Each split keeps its text from the first line on, up to 2 GB, or with no limit if you like. When you close it, Draken asks whether to save it, as plain text in a folder for the day: `~/draken/2026-12-24/019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_shop.txt`. The file is named by the session's own uuid7, so the files of a day stand in the order in which their sessions opened, and Draken never deletes one. `⌘ S` saves it at any time.
- **You always know where you are typing.** A glowing border runs around the split you are in.
- **Each split is its own.** Give the agent you talk to large letters and the logs small ones, or give each agent its own color.
- **Watch one agent while you work with another.** Make the window see-through and follow what happens behind it. Hold `⌘` and click anywhere on a Draken window behind, and it comes to the front. "Click through" in the menu of the right click turns that off.

Draken runs the agents you already have: anything that works in a terminal. It does not come with one of its own.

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

## A closer look

Look through one window at the next:

![A see-through window in front of another one, whose text shows through](docs/pictures/see-through.png)

Right-click for everything you need: split, save, a new window, colors.

![The menu of the right click](docs/pictures/menu.png)

`⌘ ,` opens every setting in one panel:

![The settings panel with its eight tabs](docs/pictures/settings.png)

*Draken drew these pictures itself, from a made-up session.*

## Keys

| Key | What it does |
|---|---|
| `⌘ D` | split the screen |
| `⌘ ⌥ ←` `⌘ ⌥ →` | select the split beside it; a click does too |
| `⌘ ⇧ ↩` | let the selected split fill the window, and back |
| `⌘ T` | new terminal in this window |
| `⌘ N` | new window |
| `⌘ 1` to `⌘ 9` | bring that terminal to the front |
| `⌘ [` `⌘ ]` | background darker, clearer |
| `⌘ {` `⌘ }` | less glow, more glow |
| `⌘ ⌥ [` `⌘ ⌥ ]` | letters fainter, stronger |
| `⌘ G` | background solid, or see-through again |
| `⌘` click | bring the Draken window behind the mouse to the front |
| hold the mouse still, then drag | move the window from anywhere; near an edge or a corner, resize it |
| `⌘ L` `⌘ ⇧ L` | next color of the letters, of the background |
| `⌘ M` | next monster |
| `⌘ R` | rain on or off |
| `⌘ E` | next level of effects |
| `⌘ +` `⌘ -` | larger, smaller letters in this split |
| `⌘ ⇧ F` | next font |
| `⌘ 0` | back to the look of the settings file |
| `⌘ S` | save the text of this terminal |
| `⌘ K` | forget the old lines |
| `⌘ W` | close this terminal |
| `⌘ ,` | settings |

## Settings

The panel is enough for most. If you would rather write them down, copy [`config.example.toml`](config.example.toml) to `~/.config/draken/config.toml`. Most changes show within a second; the file says which ones need a new terminal or a restart.

The octopus at the prompt shows up in zsh when your prompt is the one macOS ships with. If you made your own prompt, Draken leaves it alone. The rain, the glow and the octopus can all be turned down or changed in the settings.

## Working on it

```sh
cargo test --locked --workspace --all-features
```

`tools/qa/run.py` tries Draken as you would: 12 real windows with 78 terminals, typing, clicking, moving, resizing, saving and quitting. What it tries is in [`specs/qa.xml`](specs/qa.xml). It works on a copy with a home folder of its own, and your keys and your mouse stay yours while it runs.

The code follows the rules in [`rules/code.xml`](rules/code.xml), and `tools/rules.py check` finds what breaks them (it needs Python 3.10 or later). Every feature began as a spec in [`specs`](specs) and was checked against the rules in [`reviews`](reviews). If you open the folder in Claude Code, a hook holds the agent to the same rules.

Issues and pull requests are welcome.

## License

Copyright 2026 Constantin Alexander. Licensed under the [Apache License, Version 2.0](LICENSE).

Unless you say otherwise, anything you contribute is under the same license.
