# kterm

files: src/**/* tests/**/* macos/**/* Cargo.toml Cargo.lock rust-toolchain.toml clippy.toml config.example.toml
when: async speed libraries bulk spec

A Mac terminal in black and fluorescent green: several terminals stacked in one window, each with its own see-through background and letters, digital rain, and a monster at the prompt that shows what your commands and coding agents are doing. The look is `docs/look.html`; where this spec and that preview differ, this spec holds.

## Wanted

1. **A real terminal.** It runs the operator's own login shell (zsh) with their own startup files. vim, tmux, htop, less and Claude Code work: 16 million colours, mouse, alternate screen, resize, 10,000 lines of scrollback, select, copy, paste.
2. **See-through background.** Opacity from 1.0 (solid) to 0.0 (nothing but letters). One key flips it, two keys step it, and it fades over glass_fade_ms. Letters keep their full colour while the background goes. Behind them a dark halo grows as the background fades, so they stay readable on a bright desktop.
3. **See-through letters.** The same, separately, down to 0.0. The cursor is never fainter than cursor_floor, so the operator can always find it. A terminal always *starts* with letters at letters_start_floor or more, so kterm never opens looking empty.
4. **The stack.** Up to stack_max terminals in one window, drawn back to front. What is behind shows through what is in front, smaller and dimmer. All of them run all the time; keys go only to the front one.
5. **Dissolve.** One gesture melts the front terminal into rain and brings the next one forward. Let go past half and it completes; before half and it springs back. The old front goes to the back of the stack.
6. **Colours, font, size.** Any colour for letters and background, any monospace font installed, size size_min to size_max, changed live by key or in the settings file.
7. **Digital rain** behind the letters of the front terminal: mirrored half-width katakana and digits, in the letters' colour, quicker while much output arrives.
8. **Effects**, three levels: clean; glow (bloom); full (glow, scanlines, dark edges, curved glass). Mouse positions follow the curve.
9. **Decode.** New characters flicker as katakana for decode_ms, then settle. Not for more than decode_max_cells at once, not on the alternate screen, not for what the operator is typing. What is copied is always the real text.
10. **Cursor streak, glitch bell, idle rain.** The cursor leaves a fading streak; a bell jolts the picture for glitch_ms and makes no sound; after idle_rain_secs without a key the rain takes over, and the key that ends it is not sent to the shell.
11. **The monster.** Drawn at the prompt, `folder (monster) >>>`, six cells wide and two rows tall: the prompt starts with an empty row that belongs to it. Dragon, Skull, Shades, Squid, Fang or Slime as in the preview, and each terminal has its own. Moods: ready, typing, working (chomps the `>>>`; the Dragon breathes them as fire), done (hops), failed (red, shakes, until the next key), needs you (jumps, "!"), asleep. If monster_changes says so, it shape-shifts into another one with every command.
12. **Coding agents.** A row of small monsters at the top right, one per terminal, in its colour and mood; a click or its number brings it forward. When one needs the operator: its monster jumps, and if kterm is not the app in front, a Mac notification appears and the Dock icon bounces once. No second notice for that terminal until it was looked at.
13. **kterm.app**, with a monster icon, for the Applications folder and the Dock.

### Keys

| Key | Does |
|---|---|
| Cmd G | background: solid, or the last see-through value |
| Cmd ] and Cmd [ | background one step clearer, one step darker |
| Cmd Shift G | letters: full, or the last fainter value |
| Cmd Shift ] and Cmd Shift [ | letters one step stronger, one step fainter |
| Cmd Option scroll, or Cmd Option Down | dissolve to the next terminal |
| Cmd N | new terminal, in front, in the folder the operator started in |
| Cmd 1 to 8 | that terminal to the front |
| Cmd + , Cmd - , Cmd 0 | size up, down, back to the settings file |
| Cmd Shift F | next monospace font; its name shows for notice_secs |
| Cmd L , Cmd Shift L | next letter colour, next background colour |
| Cmd E , Cmd R , Cmd M | next effects level, rain on or off, next monster for this terminal |
| Cmd C , Cmd V , Cmd K | copy, paste, clear scrollback |
| Cmd W , Cmd Q | close this terminal, quit: pressed twice within quit_confirm_secs |
| Cmd , | open the settings file (made from config.example.toml if there is none) |
| Cmd Return | full screen |
| Shift Return | sends shift_return, which Claude Code reads as a new line |

Cmd is never sent to the shell, so none of these hides a shell key.

## Left out on purpose

- Tabs, split panes, a drop-down hotkey window, a menu-bar icon, find in scrollback.
- For agents: a separate copy of the project per agent, a view of what an agent changed, freezing all agents. All wanted later; each is its own spec.
- Prompt and monster marks for shells other than zsh: bash and fish run, and their monster is only ready, typing or asleep.
- Marks from inside ssh and tmux: the monster shows "working" for the whole ssh or tmux command.
- Seeing or raising *other apps'* windows. They show through when every terminal is clear, and are reached as always.
- Ligatures, images in the terminal, the kitty keyboard protocol, Nerd Font symbols (none is installed here; they show as the Mac's fallback font draws them).
- Signing and notarising for other people's Macs. The app is signed for this Mac only, so macOS asks again for folder permissions after a rebuild.

## Design choices the operator has not seen before

1. **One window.** Cmd N adds to the stack; there is no second window.
2. **The shell starts directly**, as a login shell, not through `/usr/bin/login`. The "Last login" line is gone. Reason: the engine waits for its child when a terminal closes (alacritty_terminal `tty/unix.rs:319`), and only a child that is our own is sure to obey.
3. **The prompt changes only if it is the Mac's default** (`%n@%m %1~ %# `). A prompt set in `.zshrc` is left alone, and then the monster is only at the top right.
4. **kterm never edits `.zshrc` or Claude Code's settings.** The zsh part is loaded through ZDOTDIR and hands over to the operator's own files at once. `kterm agent-hooks` prints the lines Claude Code needs for "needs you"; the operator decides where they go.
5. **What keys change is remembered** in a file of kterm's own (`look.toml`) and wins over the settings file until Cmd 0, which empties it. The settings file is never written after it was made.
6. **The app goes to `~/Applications`.** This account is not an administrator and cannot write to `/Applications`. Spotlight and the Dock work the same. The operator drags it to the Dock; kterm does not change the Dock itself.
7. **Programs may set the clipboard, never read it** (the engine's own default, `term/mod.rs:380`).

## Libraries

Approving this spec is the yes to these. Compiled together natively on this Mac on 2026-12-22 with Rust 1.95.0: 315 packages in the lock file for all systems, 154 of them built on a Mac.

| Crate | For | Instead of |
|---|---|---|
| alacritty_terminal 0.26 | the terminal engine: shell, escape codes, scrollback, selection | writing one; `libghostty-vt`, which needs a Zig build |
| winit 0.30.13 | window, keys, mouse, blur, Dock bounce | AppKit by hand, which needs unsafe code |
| wgpu 31 | drawing on Metal; shaders compiled when it starts, so no Xcode | Metal by hand, unsafe |
| cosmic-text 0.19 | finding fonts, fallback, drawing a letter | `glyphon`, which holds wgpu at 30 and lays out by line |
| arboard 3.7, no default features | clipboard text | `pbcopy` as a child process |
| notify-rust 4 | Mac notifications | `osascript`, which signs them "Script Editor" |
| serde 1, toml 1 | the settings file | a hand-written reader |
| tracing 0.1, tracing-subscriber 0.3 | the log | |
| bytemuck 1 with derive | data for the graphics chip, with unsafe code forbidden (tried) | unsafe code |
| pollster 0.4 | waiting for the graphics chip once at the start | an async runtime |

`cargo audit` on that lock file, 2026-12-22: exit 0, one warning, `ttf-parser` 0.25.1 is unmaintained (RUSTSEC-2026-0192, no known hole). It comes with the font library. Approving this spec accepts it by that name.

## Measured

On this Mac (M4, macOS 15.7.5, native release build), 2026-12-22, with a scratch program:

| What | Result |
|---|---|
| Largest screen, 5120 x 2880, at 14 pt | cell 16.86 x 34 px, so about 300 x 85 = 25,500 cells |
| Engine reading output, 300 x 85, 10,000 lines kept | 100 MiB in 1.94 s plain, 1.99 s coloured: 50 MiB/s |
| Engine holding its lock for 64 KiB | 1.2 ms |
| One terminal's full scrollback at 300 columns | 68 MiB (24 bytes a cell) |
| Laying out a full screen by line, every frame | 19 to 67 ms: too slow for 60 frames a second |
| The same from letters already drawn | 0.24 ms |
| Drawing 94 letters the first time | 8.5 ms |
| Finding the fonts at the start | 360 ms |
| Peak memory of that program | 101 MiB |
| zsh marks, plain and login shell, isolated home | start, run, end with exit code all seen; a prompt of one's own left alone |
| "needs you" written by an unrelated process to the terminal's device | seen |

The external screen runs at 30 Hz: nothing there moves faster than 30 frames a second.

Growth: output has no upper bound (a build log, `cat` of a large file), so everything is judged at 100 MiB in one go and at 8 full terminals.

## How it works

**Threads.** The main thread owns the window, keys and drawing, and never waits for the outside. The engine runs one reader thread per terminal. Three helper threads take work that may hang: *files* (settings, look, zsh part), *clipboard*, *notices*. Each is fed by a queue of helper_queue; a full queue refuses the job and says so on screen. A job not answered in helper_timeout_secs is reported failed and its helper is given no more work until it answers.

**One frame.** For each terminal that can be seen: copy its visible cells under the engine's lock; find what scrolled by matching the fingerprints of rows; mark what changed; place one quad for each letter from the letter store. Then draw back to front into one picture, make the glow at a quarter of the size, and finish with the effects. The rain is computed on the graphics chip at half size. A terminal hidden by a solid one in front is not drawn.

**The lock.** `FairMutex::lock` takes no time limit. Its wait is bounded by the engine: it lets go after 64 KiB, at the latest after 1 MiB (`event_loop.rs:24,27`), which is 20 ms at the measured speed.

**Shell marks.** kterm gives each terminal a random token and its device (`KTERM_TOKEN`, `KTERM_TTY`). The zsh part sends the window title `kterm:token:run` before a command and `kterm:token:end:code` after it; `kterm tell needs-you|working|done|failed|ready` writes the same to the device, from any process. The engine hands titles over as an event (`term/mod.rs:506,2227`). A title with the right token is a mark and never shown as a title; every other title is a title. This is why no unsafe code and no open port is needed. In the zsh part the token is written `${KTERM_TOKEN}`: `$KTERM_TOKEN:end` is read by zsh as a file-name modifier and loses letters (seen in the trial).

**A mark that lands inside another program's escape code** cuts that code short: one wrong repaint, never a stuck terminal.

**Clear windows and clicks.** macOS may pass clicks through clear pixels. kterm calls `set_cursor_hittest(true)`, which turns that off (`window_delegate.rs:1187`). The shadow is off while the background is clear. Both are looked at first in step 2 on the real window.

**The top strip** is 28 pt: window buttons, title, small monsters. If macOS keeps clicks there for dragging, the monsters move just below it and the text starts one row lower.

**Endings.** The shell ends with 0: its terminal closes; the last one closes kterm. It ends with anything else, or cannot start: the terminal stays, says what happened, and Return starts a new shell. Nothing restarts by itself.

## Waits

What decides the next frame, in one function of plain values (`pace.rs`), first line that fits:

| State | Next frame |
|---|---|
| Window hidden, minimised or covered | none; wait for an event |
| Last frame failed, n-th time in a row | frame_retry_secs doubled n-1 times, at most frame_retry_max_secs |
| Not the app in front, output arrived | 1 / unfocused_fps after the last frame |
| Not the app in front, no output | none; wait for an event |
| In front: key, resize, output, or a fade, dissolve, decode, streak or glitch running | 1 / fps_max after the last frame |
| In front, idle rain showing | 1 / effects_fps |
| In front, rain on or monster moving | 1 / effects_fps |
| In front, rain off, effects clean, monster still (monster_moves false) | none; wait for an event |

Every line that is not "none" is above zero, so no turn is free. "In front" with rain on and effects clean still counts as rain on. The idle clock and the monster's sleep are set as a wake-up time, not looked at in a loop.

## Parameters

In `src/config.rs`, all with a fallback, read from `~/.config/kterm/config.toml`. Live = takes effect without a restart. A value of the wrong shape runs on its fallback, is named once in the log and on screen, and is shown as refused by `kterm --settings`.

| Name | Fallback | Shape | Live | Does |
|---|---|---|---|---|
| letters | "#00ff41" | #rrggbb | yes | letter colour |
| background | "#000000" | #rrggbb | yes | background colour |
| letters_opacity | 1.0 | 0 to 1 | yes | see above |
| background_opacity | 0.38 | 0 to 1 | yes | see above |
| glass_opacity | 0.0 | 0 to 1 | yes | where Cmd G goes the first time |
| opacity_step | 0.1 | 0.01 to 0.5 | yes | one step of the keys |
| glass_blur | false | bool | yes | blur what is behind the window |
| cursor_floor | 0.3 | 0 to 1 | yes | faintest cursor |
| letters_start_floor | 0.3 | 0 to 1 | no | faintest letters at the start |
| letter_colours, background_colours | the preview's six each | list of #rrggbb | yes | what Cmd L and Cmd Shift L go through |
| palette | "matrix" | matrix, classic | yes | the 16 basic colours: greens with a real red, yellow and blue, or the usual 16 |
| stack_colours | "#4fd8ff" "#ffb000" "#ff4fa3" "#b9ff00" "#00ff41" | list of #rrggbb | new terminals | letters of the 2nd, 3rd ... terminal, then from the start again |
| font | "Menlo" | a monospace font | yes | an unknown name is refused |
| font_size, size_min, size_max | 15, 6, 72 | points | yes | |
| line_height | 1.2 | 1 to 2 | yes | |
| effects | "glow" | clean, glow, full | yes | |
| rain | 0.45 | 0 to 1 | yes | how much rain; 0 is off |
| monster | "dragon" | dragon, skull, shades, squid, fang, slime | yes | the first terminal's |
| stack_monsters | slime, shades, squid, skull, fang, dragon | list of monsters | new terminals | of the 2nd, 3rd ... terminal, then from the start again |
| monster_changes | "never" | never, every command | yes | shape-shifting |
| monster_moves | true | bool | yes | false: moods change, nothing moves |
| prompt | "monster" | monster, mine | no | mine: kterm never touches the prompt |
| glass_fade_ms, dissolve_settle_ms | 250, 300 | ms | yes | |
| decode_ms, decode_max_cells, typing_quiet_ms | 120, 400, 150 | ms, count, ms | yes | |
| glitch_ms, streak_ms | 180, 160 | ms | yes | |
| idle_rain_secs | 300 | seconds, 0 is never | yes | |
| asleep_secs, done_ms | 60, 1500 | seconds, ms | yes | monster moods |
| notify | true | bool | yes | Mac notification for "needs you" |
| notice_secs | 3 | seconds | yes | how long a line on screen stays |
| quit_confirm_secs | 2 | seconds | yes | |
| shell | "" | a program | new terminals | empty: $SHELL, else /bin/zsh |
| lang | "en_US.UTF-8" | a locale | new terminals | used only when LANG is not set, as from the Dock |
| option_as_alt | "left" | none, left, right, both | yes | the other Option key still types symbols |
| shift_return | ESC and Return | text | yes | |

### Tuning

| Name | Start | Unit | Set from | Live |
|---|---|---|---|---|
| fps_max | 60 | frames a second | the laptop screen | yes |
| effects_fps | 30 | frames a second | the external screen, 30 Hz | yes |
| unfocused_fps | 10 | frames a second | chosen | yes |
| frame_retry_secs, frame_retry_max_secs | 1, 30 | seconds | min-retry-secs; chosen | yes |
| stack_max | 8 | terminals | keys 1 to 8 | no |
| stack_visible | 3 | terminals drawn | the preview | yes |
| scrollback_lines | 10000 | lines | 68 MiB measured at 300 columns | new terminals |
| letter_store_max | 4096 | letters | 94 letters a font style; room for scripts and symbols | no |
| paste_max_bytes | 16777216 | bytes | chosen | yes |
| mark_max_bytes | 256 | bytes | longest mark is under 60 | no |
| config_max_bytes | 65536 | bytes | chosen | no |
| config_check_secs | 1 | seconds | chosen | no |
| look_save_ms | 500 | ms | chosen: one write after the last key | no |
| helper_queue | 8 | jobs | chosen | no |
| helper_timeout_secs | 3 | seconds | chosen | no |
| stop_secs | 2 | seconds | chosen | no |
| log_max_bytes | 5242880 | bytes | chosen | no |

Constants, marked in the code: the monster's private character U+10F0A0, the 28 pt strip, the shape of a mark.

## Budgets

Release build, M4, 300 x 85 cells on 5120 x 2880, three terminals showing, effects full.

| What | At most |
|---|---|
| Main thread's work for one frame | 4 ms |
| Graphics chip's work for one frame | 8 ms |
| Key press to the frame that shows it being handed over | one frame plus 5 ms |
| Start to a black window; to letters | 300 ms; 1 s, the operator's own shell files not counted |
| 100 MiB of output | 4 s, with a frame at least every 100 ms and keys still answered |
| Memory, one terminal with full scrollback; each more | 450 MiB; 75 MiB |
| Frames in 10 s: in front, rain 0, clean, monster still | 0 |
| Frames in 10 s: hidden | 0 |

If the graphics budget is missed, the rain and glow are drawn smaller until it holds; the letters never are.

## Steps

Each step ends with every gate green and something the operator can open.

1. **Ground.** Cargo.toml with the lints, clippy.toml, rust-toolchain.toml (`1.95.0`: the native toolchain; this Mac's default is the Intel one), release profile, settings, log. The lint checks in `rules/code.xml` become `exists`; that file asks the operator first.
2. **One plain terminal** in black and green, with see-through background and letters, colours, font and size, and kterm.app. Usable from here on.
3. **The stack** and the dissolve.
4. **Rain, glow, full**, decode, streak, glitch, idle rain.
5. **The monster**, the prompt, the marks.
6. **Agents**: the small monsters, `kterm tell`, `kterm agent-hooks`, notifications.

`macos/bundle.sh` builds the release, draws the icon (`macos/icon.py`, Python's own library only, then `iconutil`), signs it for this Mac and puts it in `~/Applications`. It replaces only an app whose identifier is kterm's.

## What the tests prove

Everything outside goes through one trait, `Outside`, that a test replaces. Drawing is tested on the real graphics chip without a window, by reading the picture back.

1. Background 0.0: a pixel with no letter has alpha 0; a letter's core pixel is the letter colour with alpha 255. Background 1.0: the empty pixel is black with alpha 255. (2)
2. Letters 0.0: no letter pixel left; the cursor is at cursor_floor. Starting with 0.0 saved gives letters_start_floor. (2)
3. Flip, step and their limits: opacity never leaves 0 to 1 and the flip returns to the last value. (2)
4. Settings: each parameter of the wrong shape runs on its fallback and is named once; an unknown key is named; a missing, empty, too large, unreadable or never-answering file leaves the last good settings. (1)
5. A live parameter changed in the file changes the next frame; one marked "no" does not and says so. (1)
6. Keys: a table of keys to bytes and actions, Option left and right, Shift Return, application cursor mode; no Cmd key gives bytes. (2)
7. Paste: bracketed when asked for, the escape character removed, one byte over the limit refused whole and said. (2)
8. The wait table: every line, and every combination of hidden, in front, output, rain, effects, monster_moves, failed; never zero; the failure waits are 1, 2, 4, 8, 16, 30, 30. (1)
9. Idle in front with everything still, and hidden: 0 frames and 0 calls outside but the settings check, counted. (2)
10. A frame that fails is tried at those waits; log lines equal tries; success returns to normal. (2)
11. Scroll finding: 0, 1, 40 and all rows scrolled; identical rows; nothing in common. (4)
12. Decode: off above decode_max_cells, on the alternate screen and right after a key; the cells and the copied text are the real ones all the while. (4)
13. The letter store: over its limit it empties, refills from the screen and the picture is the same; a new font or size empties it. (2)
14. Wide letters, combining marks, emoji and box lines land in the right cells. (2)
15. Stack: keys reach only the front; the back ones keep running; numbers, new, close and the ninth terminal refused and said. (3)
16. Dissolve: 0.49 springs back, 0.51 completes, the order after it; at 1.0 the picture equals the next terminal in front. (3)
17. A terminal behind a solid one costs no drawing, counted. (3)
18. Rain and its speed, the glitch and the streak are the same for the same time and seed, and inside their limits. (4)
19. The curve: a mouse position goes to the cell drawn under it, at the corners too. (4)
20. Marks: run, end 0, end 1, needs you; wrong token, too long, cut at every byte, landing inside another escape code: no wrong mood, no stop, never shown as a title. (5)
21. The zsh part in an isolated home: the operator's files are loaded, the default prompt becomes the monster's, a prompt of one's own stays, exit codes arrive, the monster's cells are 6 wide with an empty row above. (5)
22. Moods: every event crossed with every mood, by a table. Shape-shifting never picks the same monster twice in a row, the random number given by the test. The monster's character is not in copied text. (5)
23. Needs you: one notice until looked at; none when in front; notifications refused by the Mac still bounce the Dock and are logged once. (6)
24. `kterm agent-hooks` prints valid JSON and writes nothing. `kterm tell` outside kterm does nothing and exits 0. (6)
25. Each outside call failing, and each never answering: the main thread draws on, and the operator is told. (2)
26. Shell ends 0, ends 1, cannot start, ignores the hang-up. Quit with a shell that never ends returns within stop_secs. (2)
27. 100 MiB of output through one terminal: every line counted by the engine, memory as before. (2)
28. One terminal hanging and one failing: the others go on. (3)
29. The log of a whole run holds none of the text typed, shown, pasted or in a title. An idle minute writes nothing at info. (1)
30. After the tests: no scratch folder, no child process. (1)
31. The budgets, on a release build, run apart from the rest: `cargo test --release --test budgets`. (each step)

By eye, with the operator: clicks on a clear window, the shadow, the top strip, the look beside the preview, blur, the Dock icon, vim, tmux, htop and Claude Code.

## The spec walked as running code

- **A month open.** The log is cut at log_max_bytes and one old file is kept. The letter store, scrollback, queues and marks all have limits. The settings check is one look at one file's date a second, only while kterm is in front.
- **The Mac sleeps or the screen changes.** The picture is lost or resized: set up again and drawn at the next frame; that counts as progress. If setting up fails, the failure waits apply.
- **A program floods.** The engine reads at its own pace and the program waits when the engine is busy (the pipe is the Mac's, with a fixed size). Frames show the newest screen; decode is off.
- **The shell never reads what is typed.** Keys and pastes wait in the engine's queue (`event_loop.rs:70`, no limit of its own). kterm puts at most paste_max_bytes there before it says "not reading" and refuses more.
- **Home folder not answering.** The files helper hangs alone. The settings stay, look changes are not saved and that is said once.
- **Clipboard owner not answering.** Paste fails after helper_timeout_secs, with a line on screen.
- **Two agents need you at once.** Two notices, two jumping monsters; nothing comes forward by itself, so typing never lands in the wrong terminal.
- **Everything clear.** Background 0, letters 0, rain 0: the cursor, the window buttons and the small monsters remain.
- **All switches off.** Rain 0, clean, monster still, idle rain never: kterm draws only when something happens.
- **A thousand times the volume.** 100 GiB of output takes about 35 minutes of the engine at 50 MiB/s, in the same memory.

## Answers

- dependencies-point-one-way: Core, which uses nothing outside: `theme` (colours), `look` (opacity, size, steps), `keys`, `pace` (waits), `stack` (order, dissolve), `scroll` (what moved), `decode`, `rain`, `mood` (monster and marks), `cells` (screen copy to letters), `outside` (the trait). Edge, which uses the core: `mac` (files, clipboard, notices, shell start), `engine` (alacritty_terminal), `letters` (cosmic-text), `gpu` and `shaders/`, `app` (winit), `main`. `config` is used by all and uses only `theme`. Edge modules are joined only in `app`; none of them uses another.
- policy-is-a-parameter: The two tables under Parameters list every one with name, fallback, shape and what it does; the constants are named below them.
- a-parameter-is-live-and-cheap: The files helper looks at the settings file's date every config_check_secs while kterm is in front and reads it only when that changed; the parsed settings are one value handed to the main thread and read from memory each frame. The column Live says which need a restart or a new terminal.
- no-turn-without-progress-or-a-wait: The table under Waits, every combination of its switches tested (test 8). The helpers wait on their queue; the files helper wakes at the settings check.
- failure-backs-off: A failed frame: 1 s doubling to 30 s, no random part, as only one thing retries. Settings file: at its next check, logged when the failure starts, changes and ends. Look file: with the next change. Clipboard, notification, shell start: never by themselves, only when the operator or an agent asks again.
- batches-not-rows-not-everything: Output is taken in the engine's own batches of at most 64 KiB for each hold of the lock, 1.2 ms measured; it is a constant of that library, not a parameter of ours. A paste is one batch of at most paste_max_bytes. Nothing goes to a database.
- backfill-is-the-same-path: Does not apply: there is no stored data to work through. Scrollback is filled only by live output.
- independent-work-runs-together-under-a-limit: Terminals run at once, at most stack_max, each on its own reader thread; the three helpers run beside them, one job at a time each. In order: the output of one terminal, the keys to one terminal, the frames.
- speed-has-a-budget: The table under Budgets, at 300 x 85 cells on 5120 x 2880.
- performance-settings-are-parameters: The table under Tuning, with where each start value comes from. The values in force are logged once at the start.
- a-test-for-every-behaviour: The 31 numbered tests, each with the step it belongs to in brackets, and the list of what is checked by eye.
- no-code-before-an-approved-spec: Wanted, Left out on purpose, the line files and the line when, all above. `server` is not true of it: nothing listens, and a mark can only change a monster's mood or raise one notice.
- a-spec-is-walked-as-running-code: The section of that name. Claims about libraries carry the file and line they were read in; the shell marks, unsafe-free data and notifications library were tried. Not tried yet, so looked at first in their step: clicks on a clear window, clicks in the top strip, and whether macOS shows notifications from an app signed only for this Mac.
- a-spec-states-volume: The table under Measured, taken on this Mac by a scratch program and by `cargo audit`; the size of a screen is worked out from the measured cell.
