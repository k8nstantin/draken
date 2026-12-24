# draken

files: src/**/* tests/**/* macos/**/* Cargo.toml Cargo.lock config.example.toml
when: spec

The operator: "Call this terminal Draken". kterm gets that name, everywhere. It does nothing it did not do before. The earlier specs keep their text: where they say kterm, they now mean Draken.

## Wanted

1. **What is seen says Draken**: the app, the Dock, the menu bar, the windows ("Draken", "Draken 2"), the notices, the settings, and the questions of macOS.
2. **What is typed and what lies on the disk says draken**, in small letters: the program `draken` (`draken tell`, `draken agent-hooks`, `draken --settings`), the settings in `~/.config/draken`, saved texts in `~/draken`, its log, its shell part and its old lines in folders of that name.
3. **The operator's look comes along**: the first Draken window looks as kterm did last.
4. **One app, one place in the Dock**: Draken stands where kterm stood, and `kterm.app` is gone from Applications.

## Left out on purpose

- The icon and the monster at the start stay the blue octopus: it was asked for by name.
- The folder of the project stays `gryphon/kterm`: the rules, the approvals and this session hang on its path.
- Texts already saved in `~/kterm` are not moved or deleted. On 2026-12-23 there is no such folder.
- The previews in `docs` and the earlier specs and reviews are not rewritten.

## Design choices the operator has not seen before

1. **To macOS it is a new app** (`local.draken`, before `local.kterm`), so macOS asks again what it asked kterm, the Downloads folder first.
2. A kterm that is open while Draken is installed goes on until it is closed.
3. The old `kterm.app` is not thrown away but put into `target/bundle/kterm-before-draken.app`.
4. Programs are told `TERM_PROGRAM=Draken`.

## How it works

Every `kterm` in the code becomes `draken` and every `KTERM_` becomes `DRAKEN_`: the crate, the program, the paths, the marks between the shell part and the terminal, the variables. The constant `NAME`, which is what is seen, becomes `Draken`. The log now knows its own lines by the name of the crate and no longer by `NAME`, because the two differ in the first letter.

Installing does two things by hand, once, because one Mac has kterm and no other ever will: `look.toml` is copied from `~/.config/kterm` to `~/.config/draken` if there is none yet, and the Dock entry of kterm is pointed at Draken, after a copy of the Dock's settings is laid aside. The old settings folder stays.

No new wait, thread, library, module or parameter. One parameter gets another start value: save_folder, `~/draken`.

## Budgets

Those of `specs/windows.md`.

## Steps

1. The name in the code, the tests, the settings file and the app.
2. Installed, the look brought along, the Dock entry changed, and looked at in the real window.

## What the tests prove

1. The first window is called "Draken" and the second "Draken 2"; a terminal without a title of its own shows "Draken". (1)
2. Settings, look, shell part, log and old lines lie in folders called draken, and a saved text goes to `~/draken`. (1)
3. A real zsh in Draken gets `TERM_PROGRAM=Draken`, and its marks arrive: the monster runs with a command and falls with a failure. (1)
4. A mark that begins with `kterm:` is a title like any other. (1)
5. A line of Draken is in the log and a line of a library is not. (1)
6. A search for kterm, in small or capital letters, in the files this spec may touch finds only test 4. (1)

By eye: the name in the menu bar, the Dock and the window, the look the operator had, and one entry in the Dock.

## The spec walked as running code

- **A kterm from before is still open** and its shells write old marks: they go to that kterm, not to Draken.
- **Both are open at once**: each has its own settings, log and shell part, so neither writes over the other.
- **An agent's hooks that call `kterm tell`** would find no program. The operator's Claude settings hold none on 2026-12-23.
- **Installing fails halfway**: `kterm.app` is moved only after Draken lies in Applications, and the Dock is changed last.

## Answers

- dependencies-point-one-way: no new module, and no module uses another it did not use before.
- policy-is-a-parameter: this adds none; save_folder starts as `~/draken`.
- a-parameter-is-live-and-cheap: this reads none that is new.
- performance-settings-are-parameters: this adds none; a name costs no time.
- a-test-for-every-behaviour: the six numbered tests, each with its step.
- no-code-before-an-approved-spec: Wanted, Left out on purpose, the line files and the line when, all above.
- a-spec-is-walked-as-running-code: the section of that name.
- a-spec-states-volume: 459 places in 79 files, counted on 2026-12-23 with a search for the name in the files this spec may touch.
