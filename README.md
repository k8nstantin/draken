# Draken

A see-through terminal for the Mac, with rain, fire and a monster at the prompt. Written in Rust, drawn by the graphics chip.

![Three splits, each with its own colour and monster; the selected one is ringed by fire](docs/pictures/splits.png)

## What it does

- **Splits, as many as fit.** Each one has its own colour, monster and letter size. The selected one is ringed by fire.
- **Glass you control.** Fade the background from solid black to nothing. The letters keep glowing.
- **Click through the glass.** Click a letter of a Draken terminal behind the front one, and that terminal comes to the front.
- **A monster at the prompt.** There are six. It runs while a command runs, falls when one fails, and sleeps when you are away.
- **Made for coding agents.** An agent can tell its monster that it is working, done or stuck. When it needs you, you get a Mac notification.
- **Your text stays.** Every terminal keeps up to 2 GB of old lines, or all of them if you want. Closing it asks whether to save them in a folder for the day.
- **Settings you can click.** Every setting is in one panel. Most changes show at once; the rest say when they do.

![A clear green window in front of a pink one, whose text shows through](docs/pictures/see-through.png)

Right-click anywhere for the menu:

![The menu of the right click: colours, monsters, split screen, save, settings](docs/pictures/menu.png)

`⌘ ,` opens the settings:

![The settings panel with its eight tabs](docs/pictures/settings.png)

*Draken drew these pictures itself, from a made-up session. The desktop behind them is made up too.*

## Install

You need macOS 15 or later, Apple's command line tools (`xcode-select --install`) and [rustup](https://rustup.rs), which fetches the right version of Rust by itself. Draken is built and tested on a Mac with an Apple chip.

```sh
git clone https://github.com/k8nstantin/draken.git
cd draken
macos/bundle.sh
```

This builds `Draken.app` and puts it into the `Applications` folder of your home. Drag it to the Dock if you like.

The monster shows up in zsh when your prompt is the one macOS ships with. If you made your own prompt, Draken leaves it alone.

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
| `⌘ L` `⌘ ⇧ L` | next colour of the letters, of the background |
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

The panel is enough for most. If you would rather write them down, copy [`config.example.toml`](config.example.toml) to `~/.config/draken/config.toml`. A saved change shows within a second.

## Coding agents

Inside Draken, a program can tell the monster how it feels:

```sh
~/Applications/Draken.app/Contents/MacOS/draken tell needs-you   # or working, done, failed, ready
```

For Claude Code, `draken agent-hooks` prints the hooks to put into its settings.

## Working on it

```sh
cargo test --locked --workspace --all-features
```

The code follows the rules in [`rules/code.xml`](rules/code.xml), and `tools/rules.py check` finds what breaks them (it needs Python 3.10 or later). Every feature began as a spec in [`specs`](specs) and was checked against the rules in [`reviews`](reviews). If you open the folder in Claude Code, a hook holds the agent to the same rules.

Issues and pull requests are welcome.

## License

Copyright 2026 Constantin Alexander. Licensed under the [Apache License, Version 2.0](LICENSE).

Unless you say otherwise, anything you contribute is under the same license.
