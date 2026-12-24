# rightclick

files: src/*.rs src/compose/*.rs src/desk/*.rs tests/**/*
when: spec

One menu everywhere: a right click on any terminal opens the menu that `specs/windows.md` puts on the monster. Splitting, settings, saving and closing are done from there. And each split is a terminal of its own that only stands beside the next: it has its own theme, picked when it is made. Where this spec differs from `specs/windows.md`, this one holds; everything it does not name stays as that one says.

## Wanted

1. **Right click.** A right click anywhere on a terminal selects its part and opens the menu at the mouse. Two fingers on the trackpad and a click with Control held are the same.
2. **The same menu** from the right click and from the monster: on top the six colours and the six monsters, then the lines Copy, Paste, Split screen, New window, New terminal, Save the text, Settings, and Close this split, each with its key. Copy and Paste are new in it. In a window that is not split the last line reads Close this terminal.
3. **Split screen offers six themes.** Beside the line stand six monsters, each in its colour: the blue Squid, the green Slime, the amber Shades, the pink Dragon, the lime Skull and the white Fang. A click on one splits the part that was clicked, and the new split has that theme. A click on the line itself, Return on it and Cmd D give the new split the theme of the one it comes from; in a window as it starts that is the blue Squid.
4. **Settings** opens the settings panel.
5. **Each split has its own theme**: the colour of its letters, its monster, its background and how see-through it is. The colours and monsters on top of the menu, Cmd L, Cmd Shift L, Cmd M, Cmd [ ] and Cmd G change the split that is selected and no other. This takes the place of "one window, one theme". A window starts with one terminal in light blue with the Squid, as before.
6. **The fire has the colour of the split it encloses**: a click on a black one with neon green letters puts neon green fire around it, a click on the blue one blue fire. The thin line between two others has the colour of the left one, which is the one that was split.
7. **Close this split** asks "Save the text before it closes?". Yes: the text is saved into the folder of the day, then the split closes. No: the split closes and its text is deleted. Keep it open: nothing happens. The others share its room.

## Left out on purpose

- Lines of one's own in the menu.
- A right click for something else than the menu.
- Themes of one's own among the six: the colours come from letter_colours and the monsters from stack_monsters, so both can be changed in the settings.

## Design choices the operator has not seen before

1. **The right click belongs to kterm, also in a program that asked for the mouse** (vim, htop, tmux). With Shift held it goes to such a program.
2. **Copy is faint and does nothing when no text is selected.** The right click does not take back what is selected.
3. A right click on a small monster at the top right brings that terminal and opens its menu. While the menu is open, a right click elsewhere opens it there. While a question or the settings panel is open, a right click outside of them does nothing.
4. **What is remembered** for the next start is what the keys and the menu change in the first terminal of the first window, as today, and what is changed in the panel. In the panel the colour, the background, the monster, the see-through steps and the size of the letters are those of the selected split.
5. A new terminal (Cmd T) has the theme of the one it is opened from.
6. The menu is always whole inside the window: near the right or lower edge it opens to the left of the mouse or above it.

## How it works

The menu of step 3 of `specs/windows.md` takes the place where it opens: under the monster, or at the mouse. `menu` works out from the place, its own size and the window where it lies. `desk/pointer` asks what is under the mouse in the order of that spec; a right press on a part, a small monster or a prompt's monster selects that terminal and opens the menu. A press with Control and the left button is turned into a right one before anything else sees it. Its release does nothing. Each line gives the command its key gives, so there is no second way to split, save or close.

The look stays with the terminal, where it is today. A split and a new terminal take a copy of the look of the one they come from; a pick among the six changes the colour and the monster in it. Each part paints its own background, over its width up to the top of the window, so that two parts can be clear and solid side by side. The window throws a shadow only when all its parts are solid. The six themes: the first colour of letter_colours with the last monster of stack_monsters, then the second colour with the first monster, and so on.

No new wait, thread, library or parameter. An open menu asks for no frame of its own.

## Budgets

Those of `specs/windows.md`.

## Steps

1. The theme of each split, the right click, the six themes to split with, the two new lines and the name of the last one, built together with the parts and the menu of `specs/windows.md`.
2. Looked at in the real window together with that spec's step 7.

## What the tests prove

1. A right press, and a left one with Control, in each of three parts selects that part and opens the menu; no program gets a byte. (1)
2. The menu lies whole inside the window for a click in each corner and in the smallest window. (1)
3. Every line does what its key does, once, for the part that was clicked: a split stands to the right of that part, a close asks about that one. (1)
4. Close this split: Yes leaves a file with all its text and then closes, No closes and leaves no file, Keep it open and Escape leave the part as it was. (1)
5. Selected text outlives the right click, and Copy puts it on the clipboard; without any, Copy does nothing. Paste gives the clipboard to the part that was clicked. (1)
6. With a program that asked for the mouse the right click opens the menu, and with Shift held the program gets it, counted in its own part. (1)
7. With the menu open a right click elsewhere moves it; with a question or the panel open it changes nothing. (1)
8. Each of the six gives a split of that colour and monster; the line itself, Return and Cmd D give the theme of the one it comes from, its background and see-through steps too. (1)
9. Three splits in three themes: colour, background, monster and see-through steps changed in one leave the other two as they are, in the picture as the chip paints it. (1)
10. The fire has the colour of the selected split and changes with a click; a line between two others has the colour of the left one. (1)
11. A solid split beside a clear one: each has its own background to its edge and to the top, and the window has no shadow. (1)

## The spec walked as running code

- **The part closes by itself while its menu is open**, because its program ended: the menu closes with it, and no line of it can reach another part.
- **There is no room for a split**: the menu closes and kterm says so, as with Cmd D.
- **The idle rain is on**: the first click only wakes, as today.
- **A right click on a line between two parts or on the strip at the top** opens the menu of the selected part.

## Answers

- dependencies-point-one-way: no new module. `menu` stays core and uses `commands` only; `desk` uses `menu`; `compose` draws it. No edge module changes.
- policy-is-a-parameter: this adds none. The look of the menu is a constant, as in `specs/windows.md`.
- a-parameter-is-live-and-cheap: this reads none that is new.
- performance-settings-are-parameters: this adds none; a menu is drawn with the frame that is drawn anyway.
- a-test-for-every-behaviour: the eleven numbered tests, each with its step.
- no-code-before-an-approved-spec: Wanted, Left out on purpose, the line files and the line when, all above.
- a-spec-is-walked-as-running-code: the section of that name.
- a-spec-states-volume: one menu in one window, with eight lines and eighteen pictures, whatever number of parts there is.
