# windows

files: src/*.rs src/compose/*.rs src/desk/*.rs src/gpu/*.rs tests/**/* config.example.toml
when: spec

Many windows, each split into as many terminals side by side as the operator adds, slim fire around the one that has the keys, a size of letters for each, a theme for each window, a menu on the monster, a panel with all settings, a scrollback without end, and its text saved in a folder for each day. It starts in blue, with the Squid and blue rain. The look is `docs/split.html`; where this spec and that page differ, this spec holds. Where it differs from `specs/kterm.md` or `specs/sign.md`, this one holds.

## Wanted

1. **Split.** Cmd D puts a new terminal to the right of the selected one, as often as the operator wants: two, three, four, five and more stand side by side, each as high as the window. The new one gets its equal share of the width and the others give up theirs alike, so without a pulled line all are equally wide. It starts in the folder the selected one stands in, and gets the keys. When a part would have fewer than 10 columns of its own letters kterm says that there is no room: a wider window or smaller letters make some. What runs in the other parts runs on, untouched.
2. **Selecting.** A click into a part selects it: it gets the keys, and the click does there what it does today. Cmd Option Left and Right select the part next to it. The wheel scrolls the part under the mouse and selects nothing. Text is selected and copied in each part by itself. The lines between the parts are pulled with the mouse.
3. **The fire.** In a split window the selected part is enclosed in fire on all four sides: slim, moving, in the colour of the window's theme, blue in a blue window, green in a green one. A click into another part moves it there. Between the other parts is a line as thin as a hair. Only the window with the keys burns; in the others all lines are thin, so that no fire lies behind the letters of a see-through window. Windows keep the edge they have, and a window that is not split has no fire.
4. **The menu.** A click on the monster at the prompt in use, or on the small monster of the selected terminal at the top right, opens a menu under it. On top the six colours and the six monsters: a click picks one, the window changes at once, and the menu stays open. Then the lines Split screen, New window, New terminal, Save the text, Settings, Close, each with its key; the line under the mouse lights up, a click does it, and so do the arrows and Return. A click elsewhere or Escape only closes the menu; any other key closes it and goes where it always goes. The small monster of another terminal selects that one, as today.
5. **Many windows.** Cmd N opens another window, a little lower and to the right. **Cmd T** opens a new terminal in the same window, as Cmd N did until now. Each window has terminals, splits and looks of its own. Cmd and the key left of 1 goes to the next window. kterm ends with its last window.
6. **Through the glass.** A click on the text of a kterm terminal that shows through the selected one brings that terminal to the front, be it behind in the same window or in another window. Where the front one has a letter of its own the click stays there. Only kterm's own terminals, not other apps.
7. **Scrollback without end.** The newest scrollback_lines stay in memory as today; every older line moves to the disk and is there when the operator scrolls back. Each terminal has its own. A slider in the panel says how much of it is kept, from nothing through 2 GiB, the start, up to unlimited. While a terminal is scrolled back a thin bar at its right shows where, and can be pulled.
8. **Saving.** Cmd S, or the menu, writes everything the terminal still holds, from its first line to its last, as plain text into `~/kterm/2026-12-23/08.31.24 shop.txt`: a folder for the day, then the time and the name of the folder it stands in. kterm says where.
9. **Closing asks.** Cmd W, the menu's Close, the red button and a program that ends with 0 ask "Save the text before it closes?": Yes (Y or Return), No (N), Keep it open (Escape). Cmd Q asks once for all terminals of all windows. After No, or without an answer because kterm ended, the text is gone. A terminal in which no key was ever pressed closes without a question. This takes the place of pressing Cmd W or Cmd Q twice.
10. When a part is closed the others share its room, each in proportion to its width. Cmd Shift Return lets the selected part fill the window, and puts it back.
11. **One window, one theme.** The theme is the colour of the letters, the background and the monster. It belongs to the window: what a key, the menu or the panel changes of it changes for all terminals of that window, and a split or a new terminal has it from the start. Every new window starts in light blue (#4fd8ff) with the Squid. Cmd L goes on to green, amber, pink, lime and white, Cmd M to the next monster. So windows are told apart by their themes, and a click through the glass brings the one that is wanted.
12. **One colour for everything in it.** Rain, monster, fire, cursor, prompt, menu, panel and glow have the colour of the letters. The black, grey and white that programs use take on that colour too; until now they were always greenish. Red, green, yellow, blue, magenta and cyan mean something to programs and stay.
13. **The rain falls in every part**, behind its letters, in the colour of the theme, and at any clearness of the glass: from solid black to nothing but letters and rain. Cmd [ and Cmd ] step the glass, Cmd G flips it, Cmd R stops the rain, as today.
14. **The settings panel.** Settings in the menu, or Cmd comma, opens a panel at the right side of the window with every setting kterm has, in eight tabs: Look, Glass, Text, Monster, Motion, Saving, Shell, Limits. Each has its name, one line that explains it, and something to change it with: colours and monsters to pick, a slider, on and off, a choice, less and more, or a field to type in. A change shows at once behind the panel and is remembered; where it holds only for new terminals or after a restart the panel says so. A setting that was changed has a button that puts its start value back. A wrong value is not taken, and the panel says what is allowed. Escape closes it. The programs run on while it is open and get no key and no click from it.
15. **Letters for each part.** Cmd + and Cmd − change the size of the letters in the selected part only; its program is told its new columns and rows, and no other part changes. A new split starts with the size of the part it was split from. So the part one works in has large letters, and those in which agents are only watched have small ones and show more.
16. **An agent that calls.** When an agent in a part that is not selected needs the operator, the line around that part blinks slowly in red until the part is selected. Its monster jumps and the Mac notifies, as today.

## Left out on purpose

- Splitting a part into one above the other: the operator wants them side by side only.
- Sending the text selected in one part to another. Wanted next: its own spec.
- Selecting text across the edge of the block of old lines that was read from the disk: at that edge the selection ends. Saving has all of it.
- Opening the windows and splits of the last time again.
- Seeing or raising other apps' windows.
- Searching in the scrollback.

## Design choices the operator has not seen before

1. **The selected part shows by three things:** the fire, the solid cursor (hollow in the others), and the line under its small monster at the top right. Behind the menu and the panel nothing is selected or typed.
2. **Behind a split window no terminal of the same window shows**, only what is behind the window. One that is in no part runs on behind; its small monster or its number puts it into the selected part.
3. **What is remembered for new windows.** What changes the theme in the first window is remembered, as today, and so is the size of the letters of its first terminal, and so is all that is changed in the panel. What a key or the menu changes in a further window belongs to that window alone. With new_look on next, each new window takes the next colour and monster by itself: green Slime, amber Shades, pink Dragon, lime Skull, blue Fang.
4. **The old lines lie in a file without a name.** kterm takes the name away as soon as it has made it, so no other program can open it, and it is gone when the terminal closes, also when kterm crashes. Only terminals with more than scrollback_lines lines ever have one.
5. **What is erased is erased everywhere.** Cmd K, and a program that erases the scrollback (`clear` does), erase the old lines on the disk too.
6. **Unlimited ends before the disk is full.** Whatever is kept, disk_free_min_bytes, 10 GiB, stay free: before that the oldest lines go, and kterm says so once. The start is 2 GiB for each terminal, about 25 million lines of 80 letters, and not unlimited, so that a program that prints without end does not eat up the disk unnoticed.
7. **Quit from the Dock, or the Mac shutting down, asks nothing** and saves nothing: the Mac leaves no time for a question.
8. **Another app between two kterm windows is not known to kterm.** A click on it through the glass can bring up a kterm window that lies behind it, if that has text at the same place.
9. **Dissolve** works in a window that is not split, as today. In a split one it does nothing, as nothing of the same window lies behind.
10. **The windows keep their size** when they are split. 110 columns make two of 53.
11. **Until now each terminal had a look of its own**, and the 2nd, 3rd and further ones took other colours. That goes over to the windows. The see-through steps too are the window's.
12. **The settings file is still never written.** The panel writes to kterm's own `look.toml`, as the keys do; that file wins over the settings file until Cmd 0. Cmd comma opened the settings file until now; the panel has a button for it.

## Measured

On this Mac, 2026-12-23, at a load of 16 to 19 from other programs, with a scratch program: engine, a thread that moves old lines, a file without a name, 110 x 50 cells, 10,000 lines in memory.

| What | Result |
|---|---|
| 600,000 coloured lines, moved and read back | none missing, none out of order; 47 MiB on the disk, about 83 bytes a line |
| 200,000 lines that wrap at 53 columns | none missing, none out of order |
| The same 600,000 without and with moving | 3.0 s and 4.3 to 4.4 s |
| 1,000,000 empty lines without and with moving | 2.4 s and 3.2 s |
| Longest hold of the engine's lock, 4,000 lines at a time | 8.5 ms with text, 72 ms with empty lines |
| Memory, 600,000 coloured lines, without and with | 32 MiB and 110 to 129 MiB |
| Laying out 5,000 old lines again at another width | 10 to 11 ms |

Free on the disk: 50 GiB.

## How it works

**A window is a desk.** Today's `desk` holds everything of one window but the window itself. There is one for each window, with its own helpers, letters and picture, so that what hangs in one does not hold another. A new core module `windows` holds what is common: the windows from the front to the back in the order in which they last had the keys, the look they share, and which terminal is hit by a click. The library tells no order of windows; the order of the keys is the Mac's own for windows of one app. A new window starts from the settings another one has already read, so it reads no file.

**Parts.** A new core module `parts` holds a window's parts as a row from left to right, each a terminal's number and its share of the width. Adding, closing, pulling a line, finding the neighbour and the rectangles are functions of plain values. The terminal in front of the window's stack is the selected one, so every command that acts on the front one works as today. `layout` gives each rectangle its columns and rows. A part is a layer that begins at another place: the picture has one layer for each terminal from the start.

**The menu, the question and the panel** are drawn by kterm above the window's parts, from one list of places that the mouse is asked against. The panel is built from the one table of parameters in `config`: name, explanation, shape and limits are there today; each gets the tab it stands in, so a new one cannot be missing from the panel. A pick goes the way a key's change goes: checked by the same shape as a line of the settings file, taken by `adopt`, remembered. While the panel is open it asks for a frame only when something in it changes.

**The fire** is made of small squares along the four sides, by functions of the time and the place alone; it keeps no state. It moves with the frames the monster already asks for (effects_fps), and stands still with monster_moves false. It lies in the room around the parts, which is the same around each, so that nothing moves when another part is selected, and over no letter.

**The letters.** The size belongs to the terminal, `layout` works out columns and rows for each part from its own cell. The store of drawn letters holds several sizes side by side: the size becomes part of its key, and letter_store_max stays the limit for all together. Cmd 0 gives the selected part the size of the settings file again.

**The colours.** The palette `matrix` works out its black, grey, white and bright white from the terminal's letters: a share toward white, then a share toward black. With green letters they come out as they are today, within 2 of 255. The palette `classic` stays as it is.

**The mouse.** What is under it is asked in this order: a question or a menu, a small monster, the strip, a line between parts, the monster at the prompt, a letter of the terminal there, a letter of a terminal behind it, the terminal there. A press and a release at the same place are a click; a drag selects text. A program that asked for the mouse gets its clicks, but for those with Cmd held, which go through the glass.

**The folder.** After its mark `end` the zsh part sends one more before each prompt: `kterm:token:at:folder/`. The mark `end` forgets the folder, `at` brings the new one; the slash at the end proves that it came whole. A folder with a control character in its name is not sent. The helper that starts the shell looks whether the folder is there; if not, or with another shell than zsh, it is the one kterm was started in, and a warning is logged. No folder name is logged.

**Old lines.** Each terminal gets a keeper, a thread that wakes with the engine's output. When more than scrollback_lines and 1,000 lines wait it takes the oldest out under the engine's lock, at most 4,000 at a time, and writes them outside of it, with their colours, wrapped rows joined. The engine may hold 4 million lines, so that none is lost while the keeper waits for its turn; when more than 1 million wait, it writes with the lock held, and the program waits instead. The lines lie in files of 64 MiB, of which the oldest goes when history_max_bytes is reached, or when less than disk_free_min_bytes is free. How much is free a helper asks the Mac's `/bin/df` before each new file; without an answer the keeper goes on as if history_max_bytes were 2 GiB. In memory stays the place of every 1,000th line. The keeper knows that the scrollback was erased when the engine holds fewer lines than it left there and no size changed. A program that erases and prints more than scrollback_lines in the same blink goes unnoticed: then the old file stays until the next erasing or the closing.

**Scrolling back.** Past the lines in memory a helper reads a block of 5,000 older lines and lays them out at today's width; the terminal shows that block, and the next one is read before its end is reached. New output does not move what is looked at. A key that is sent goes back to the newest line, as today.

**Saving** is a job for a fourth helper with a time limit of its own. It takes the lines on the disk, those in memory and those on the screen, as they were at one moment, and writes them to a new file only the operator can read. The day and the time come from the Mac's `/bin/date`. A file that is there already is never written over: the name gets a number. While a save runs before closing, the terminal stays and says so. If it fails, kterm says why and the terminal stays open.

| Parameter | Start | Shape | Live | What it does |
|---|---|---|---|---|
| fire_width | 6 | 0 to 12 points | yes | how wide the fire around the selected part is; 0 makes it a plain line |
| new_look | "start" | start, next | new windows | whether a new window has the start theme or the next one |
| letters | "#4fd8ff", until now "#00ff41" | #rrggbb | yes | letter colour; remembered |
| monster | "squid", until now "dragon" | as today | yes | the window's; remembered |
| letter_colours | blue first, then green; until now green first | as today | yes | what Cmd L goes through |
| stack_colours | green, amber, pink, lime, blue; until now blue first and green last | as today | new windows | letters of the 2nd, 3rd ... window, with new_look on next |
| stack_monsters | slime, shades, dragon, skull, fang, squid; until now the Squid third and the Dragon last | as today | new windows | their monsters |
| ask_save | true | true, false | yes | whether closing asks to save |
| save_folder | "~/kterm" | 1 to 1,024 bytes, from `/` or `~/` | yes | where the folders of the days are made |
| save_timeout_secs | 120 | 5 to 3,600 | restart | how long one save may take |
| history_max_bytes | 2 GiB | 0 to 1 TiB, or "unlimited" | yes | the most old lines on the disk, for each terminal; 0 keeps none. In the panel a slider: 0, 50 MiB, 100 MiB, 500 MiB, 1, 2, 10, 50 GiB, unlimited, each with the lines it holds at 83 bytes |
| disk_free_min_bytes | 10 GiB | 1 to 100 GiB | yes | what always stays free on the disk; the oldest lines go first |
| windows_max | 16 | 1 to 64 | yes | the most windows |
| stack_max | 32, until now 8 | 1 to 64, until now 8 | restart | the most terminals of one window |
| mark_max_bytes | 1,100, until now 256 | 64 to 4,096 | restart | the longest mark a shell or an agent may send |

quit_confirm_secs goes: nothing is pressed twice any more. Cmd 1 to 9 bring the first nine terminals.

Constants: the bites of the keeper, the size of a block and of a file, the movement of the fire, the look of the menu and the question, and how much lower a new window opens.

## Budgets

Those of `specs/kterm.md` hold: with four parts in four sizes of letters, the rain, the fire and the panel open, 4 ms of main thread and 8 ms of graphics chip a frame; 100 MiB of output in 4 s with a frame at least every 100 ms, the old lines kept. New: another window shows its letters within 700 ms, the operator's own shell files not counted, and adds at most 230 MiB with one terminal; memory after 100 MiB of output is at most 150 MiB above what it was.

A budget that is missed while other programs load the Mac is measured in turns against the state before this change, and both numbers are told.

## Steps

1. The mark `at` and the folder a shell starts in.
2. The parts: splitting, selecting, the lines, the fire, a size of letters for each, an agent that calls, the rain in each, the theme of the window.
3. The menu, the settings panel, saving, and the question before closing.
4. The old lines on the disk.
5. Many windows.
6. The click through the glass.
7. Every test twice, the budgets on the release build, the app installed again and looked at in the real window with the operator's own shell files and Claude Code in one part. The operator's remembered look has green and the Dragon from before; the builder sets these two to blue and the Squid once, keeps the rest, and keeps a copy of the file. Then the builder puts it into the Dock, as the operator asked; kterm itself never changes the Dock.

## What the tests prove

1. A real zsh tells its folder before each prompt, also one with spaces, umlauts and semicolons; a mark cut short, or a folder with a control character, tells none, and the old one is forgotten. (1)
2. A shell started in a folder stands there; if that is gone, it stands in kterm's own, and the log warns without a name. (1)
3. Splitting again and again, from the first, a middle and the last part: the parts stand from left to right, fill the window without a gap or an overlap, and differ by at most one column when no line was pulled; each program is told its own size, the new one was ordered in the folder of the selected one and has the keys, and no other program got a byte. (2)
4. No room, and stack_max reached: nothing is split, and kterm says why. A shell that cannot start, or whose helper never answers, leaves the other parts as they were. (2)
5. A click and Cmd Option with Left and Right select the right part, and stop at the first and the last; the wheel selects nothing and scrolls the part under the mouse; a selection pulled over a line stays in its part; a program that asked for the mouse gets places counted in its own part. (2)
6. A line pulled to both ends stops there; the window made small and large again leaves the shares as they were. (2)
7. Each part's letters, rain and monster lie inside it, in the picture as the chip paints it, also on curved glass. (2)
8. The fire lies on the four sides of the selected part, around no other part and no window, and over no letter; a click and the keys move it; the same time gives the same fire; it has the colour of the window's letters, also after Cmd L; it is as wide as fire_width says, and with 0 a plain line; it is still with monster_moves false and then asks for no frame; a window without the keys has thin lines; none in a window that is not split; selecting another part changes no part's place or size. (2)
9. Closing any part gives its room to the others in proportion; Cmd Shift Return there and back changes no other size. (2)
10. Each line, colour and monster of the menu does its command once; a click elsewhere and Escape only close it; another key is not lost; no click on it reaches a program; an open menu asks for no frame of its own. (3)
11. Each way to close asks; Y, Return, N and Escape do what they say; no other key is an answer or reaches a program; Cmd Q asks once for all; without a key ever pressed, or with ask_save false, nothing is asked. (3)
12. A saved file holds every line in order as plain text, with `>>>` for the monster's prompt, in the folder of the day; it can be read by the operator only; a name that is taken gets a number. (3)
13. A save that fails, whose disk is full, or that never answers: kterm says so, the terminal stays open, nothing half-written is called saved. (3)
14. 300,000 numbered, coloured, partly wrapped lines through a real shell: all of them, once and in order, by scrolling and by saving; also when the width changes in the middle. (4)
15. While the operator looks at old lines and output goes on, the picture stays; a key goes to the newest line. The bar stands where the lines are, pulled to its ends it shows the first and the last line, and it is gone at the newest. (4)
16. Cmd K and `clear` erase the old lines; closing frees the disk; no file of kterm's can be found by name while it runs. (4)
17. The disk is full, history_max_bytes is reached, with "unlimited" less than disk_free_min_bytes is free, or `/bin/df` does not answer: the program runs on, kterm says it once, and the lines after that are there. (4)
18. Two windows: each has its own terminals, looks and splits; a key in one changes nothing in the other but what is remembered; look.toml holds the last change of either; closing one leaves the other; the last one ends kterm; windows_max holds. (5)
19. A window without the keys draws only when its program printed something. An agent in it that needs the operator calls with a notification that names window and terminal. (5)
20. The click through the glass: a letter of the front one keeps it; a letter behind brings its terminal, in the same window and in another; the nearest one wins; a solid front, an empty place and a drag bring nothing; with a program that asked for the mouse only a click with Cmd does. (6)
21. Wrong values of each new parameter run on their start value and are named once. (2, 3, 4, 5)
22. Without a remembered look the first terminal of a first and of a second window is blue with the Squid, and so is every split; Cmd L in one part turns all parts of that window green, and no other window; with new_look on next the 2nd to 6th window have the colours and monsters above. (2, 5)
23. In the picture as the chip paints it, rain and fire have the colour of the window's letters, with the background at 0, at 0.5 and at 1, and after Cmd L they have the new one. (2)
24. The four neutral colours of the palette `matrix` lie within 2 of 255 of today's with green letters, are bluish with blue ones, and the other twelve and `classic` do not change. (2)
25. Every parameter of the table stands in the panel once, in one tab, with its explanation. For each one a change by the panel is in force, or named as waiting, and is in look.toml; a value outside its limits is refused and nothing changes; the start value comes back. A test goes through all of them. (3)
26. The panel in the smallest window and at the largest letters: all of it can be reached by scrolling; no key and no click on it reaches a program; Escape closes it. (3)
27. Cmd + and Cmd − in one of three parts: only its letters change in the picture, only its program is told a new size, and that is right for its own cell; a new split has the size of the one it came from; four parts with four sizes draw each letter in its own size, also when letter_store_max is reached. (2)
28. An agent in a part that is not selected needs the operator: that part's line blinks in red and no other's, and stops when it is selected; with monster_moves false it is red and still. (2)
29. The budgets, with four parts, the rain, the fire and the panel. (7)

Every test runs twice in step 7, the second time in another order. A handful of things is broken on purpose in a copy to see the tests catch it.

By eye, in the real window: Claude Code beside a shell, an agent in each of three parts with small letters and one part with large ones, five parts, the fire at three widths, two windows over each other solid and clear, the click through, the question, a saved file, 100,000 lines scrolled back.

## The spec walked as running code

- **An agent is in the middle of an answer when its part is split.** It is told a new size and paints again, as when a window is made smaller. Claude Code may then erase the scrollback and print its whole talk again: what stood before it is gone from the old lines too.
- **A program prints without end**, 50 MiB a second: 2 GiB are full after 40 seconds, then the oldest 64 MiB go each time. The program never waits for the window, only for the disk.
- **Ten terminals flood at once.** Each has its reader and its keeper; the disk is shared, and the programs wait.
- **The disk is full.** The keeper stops keeping old lines, says so once, and tries again with the next 64 MiB.
- **The keys are pulled away while a question is open**, by another window: the question stays and is answered when the operator comes back.
- **The operator answers Yes, and the save hangs** on a network drive: after save_timeout_secs kterm says so, and the terminal is still there.
- **Two windows change the look at the same time.** The keys are in one window only; the change goes to the others in the same turn.
- **A window is on a second screen with other pixels.** Each window draws its letters for its own screen.
- **An older settings file** with quit_confirm_secs: kterm names it once as unknown, as today.

## Answers

- dependencies-point-one-way: `parts` (the row) uses `stack`'s numbers; `fire` uses `units`; `menu` uses `commands`; `panel` uses `config` and `menu`; `windows` uses `desk`. These five are core and touch nothing outside. The edge has `past` (the nameless files and the keeper, used by `engine`) and the save and the folder in `mac`. `app` uses `windows`. None is used by what it uses.
- policy-is-a-parameter: the table above; the constants are named below it, and every parameter can be changed in the panel. `/bin/date` and `/bin/df` stand beside `/usr/bin/open` in `config`.
- a-parameter-is-live-and-cheap: read from the settings in memory, `fire_width` each frame, the others when they are needed; the file is looked at every config_check_secs by the window that has the keys.
- performance-settings-are-parameters: `history_max_bytes` 2 GiB, from 83 bytes a line and 50 GiB free; `save_timeout_secs` 120 s, for 2 GiB at a slow 20 MiB/s; `windows_max` 16 and `stack_max` 32, from memory: 75 MiB for each full terminal; `mark_max_bytes` 1,100 bytes, from the longest path of 1,024.
- a-test-for-every-behaviour: the twenty-nine numbered tests, each with its step, and what is checked by eye.
- no-code-before-an-approved-spec: Wanted, Left out on purpose, the line files and the line when, all above.
- a-spec-is-walked-as-running-code: the section of that name.
- a-spec-states-volume: the section Measured; at most 298 x 82 cells in a window on 5120 x 2880, 16 windows, 32 terminals in each, 2 GiB of old lines for each terminal at the start, or all but 10 GiB of the disk.
