# sign

files: src/*.rs src/compose/*.rs src/desk/*.rs tests/**/* config.example.toml
when: spec

The three arrows after the monster become three living letters of the rain, and two keys turn the glow up and down. The look is sign 3, "Code", of `docs/prompt.html`; where this spec and that page differ, this spec holds. Where it differs from `specs/kterm.md`, which still calls for `>>>` and gives Cmd { and Cmd } to the letters, this one holds.

## Wanted

1. **The sign.** In the room of the three arrows stand three mirrored letters of the rain that keep changing, each at its own pace. Typing: they change faster. Needs you: faster than ready, slower than typing. Failed: they stand still, turn red and read ﾀﾞﾒ, not mirrored.
2. It takes the colour of the terminal's letters and fades with them.
3. While a command runs nothing changes: the arrows run into the monster, and the Dragon breathes fire.
4. Prompts gone by show the sign still and faint, like their monsters.
5. **The bracket keys.** Cmd [ and Cmd ] stay as they are: background darker, clearer. **Cmd {** (Cmd Shift [) makes the glow weaker and **Cmd }** (Cmd Shift ]) stronger, by glow_step, from 0 (none) to 3 (three times today's). kterm says the new value for notice_secs and remembers it; Cmd 0 goes back to the settings file. With effects at `clean` there is no glow: there the key for more switches to `glow` at the strength it had, and the key for less does nothing.
6. The letters' own fade, on Cmd { and Cmd } until now, moves to **Cmd Option [** (fainter) and **Cmd Option ]** (stronger). Cmd Shift G still flips it.

## Left out on purpose

- The other five signs of the preview and a key to go through them: the operator wants only number 3 for now.
- A sign or a glow of its own for each terminal: both hold for the whole window.
- A sign in a prompt of one's own: only the monster's prompt has one.

## Design choices the operator has not seen before

1. **The shell still writes `>>>`.** kterm paints the sign over it, so copied text reads `~ >>> git status` as today, and nothing in the zsh part changes.
2. **The arrows stay as a line in the settings file**, `sign = "arrows"`, with no key.
3. When the monster sleeps or is glad, the sign does what it does when ready.
4. Where the letters' fade goes was not asked and is the builder's choice.

## How it works

`cells` leaves out the three letters after a monster's mark, but only if they are `>>>` in the same row; otherwise they stay letters and no sign is drawn. A new core module `sign` says, from the mood and the time, which three letters stand there, how bright they are and whether they are mirrored. `compose` places them. The sign keeps no state: the same time gives the same picture. Its letters come from the letter store at the size of the cell: at most the 66 that the rain and ﾀﾞﾒ are made of.

The glow is the strength the finishing pass has today (by effects level) times the parameter glow. At 0 the glow passes are not run, as with `clean`.

No new wait, no new thread, no new library. The moving sign is drawn with the frames the moving monster already asks for (effects_fps). With monster_moves false it stands still and asks for none.

| Parameter | Start | Shape | Live | What it does |
|---|---|---|---|---|
| sign | "code" | code, arrows | yes | what stands after the monster |
| glow | 1.0 | 0 to 3 | yes | the strength of the glow; 1 is today's |
| glow_step | 0.25 | 0.05 to 1 | yes | one step of its two keys |

Constants, as in the preview: how fast the letters change.

## Budgets

Those of `specs/kterm.md` hold with a sign in each of the three terminals: 4 ms of main thread and 8 ms of graphics chip a frame. One sign is three letters.

## Steps

1. The three parameters, the keys, `sign`, its place at the prompt, and the glow.
2. The budgets on the release build, the app installed again, and looked at in the real window with the operator's own shell files.

## What the tests prove

1. The three letters are of the rain, mirrored, and change: when typing more often than when needed, when needed more often than when ready. (1)
2. The same time gives the same letters; with monster_moves false all times do, and no frame is asked for. (1)
3. After a failure they read ﾀﾞﾒ, red, not mirrored, and stand still. (1)
4. At the prompt in use the arrows are gone and the sign is there; with `arrows` the picture is the one of today. (1)
5. Copied text still holds `>>>`. (1)
6. A mark without `>>>` behind it in its row, as when the window is very narrow, keeps its letters and gets no sign. (1)
7. While a command runs the picture is the one of today. (1)
8. A prompt gone by has a still, faint sign. (1)
9. A wrong value of `sign`, `glow` or `glow_step` runs on its start value and is named once. (1)
10. The six bracket keys: plain moves the background, with Shift the glow, with Option the letters, and none of them anything else or a byte to the shell. (1)
11. The glow: each step, both ends, from `clean`, written to look.toml, taken back by Cmd 0. (1)
12. More glow is more light around the same letters, 1.0 is the picture of today, and 0 is the picture of `clean`. (1)
13. The budgets, with signs and glow at 3. (2)

By eye, in the real window with the operator's own shell files: the sign when ready and after a failure, the glow at 0, 1 and 3.

## The spec walked as running code

- **A screen full of prompts.** At 85 rows and three rows a prompt, 28 signs of three letters. They stand still and are laid out once with their screen, not each frame.
- **A very narrow window.** The arrows wrap into the next row: test 6.
- **An older look.toml** has no `glow`: the settings file's holds.
- **A program prints the mark's letter.** It gets a monster as today, and a sign only if it prints `>>>` in the right cells too: a picture, nothing more.
- **No font has the rain's letters.** The Mac's fallback font draws them, as it does for the rain today.

## Answers

- dependencies-point-one-way: `sign` is core: it uses `config`, `mood`, `rain`'s letters, `theme` and `units`, and none of them uses it. `compose` uses `sign`. No edge module changes.
- policy-is-a-parameter: `sign`, `glow` and `glow_step`, in the table above. The constants are named below it.
- performance-settings-are-parameters: this adds none. Neither the sign nor the strength of the glow changes how much work a frame is, but for glow 0, which saves the glow passes.
- a-parameter-is-live-and-cheap: read from the settings in memory each frame, like `monster`; the file is looked at every config_check_secs as today.
- a-test-for-every-behaviour: the thirteen numbered tests, each with its step, and what is checked by eye.
- no-code-before-an-approved-spec: Wanted, Left out on purpose, the line files and the line when, all above.
- a-spec-is-walked-as-running-code: the section of that name.
- a-spec-states-volume: three terminals of 300 x 85 cells on 5120 x 2880, at most 28 prompts a screen.
