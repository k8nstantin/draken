# Review of 11_drop_anything

file: src/app.rs cc262d6169335a2593ba071d6209938321c6e68a742d5cfc7e18a2681def6179
file: src/desk.rs 277fea0c6978c561dbf3cdc89da52390b9be0d452bcb6b546a7e89a41891b756
file: src/desk/dropping.rs b1b402364898a27d615b7fc02d059dfde17c169442f44f0b22d20a25667b6e80
file: src/hand.rs 63f8c66d3d9ba354aefbede1210845c47c072e98a1c3b91de832ed082418ad01
file: src/paste.rs dc079135ad221c2eed21d36014338ee32660247aad90c9b55d052ef088953f5d
file: tests/shells/marks.rs 74bedf85c34f52cab65bb7fdf8a250f0a43c9e6f45eb64c9b5588a80a7e07ce6
file: tests/whole/dropping.rs 161cd17fa8112b6505300f21f0387573b5be4980bfbf9abf796ffe94504a009e
file: tests/whole/main.rs fab150da18745fd14c1f8c3d5b20cc4158a032c5086560a0d0b898b73a90b665
file: tools/qa/run.py 47d873c24011947e1ae2138776fc2560fa5554834fe0765e7b69b17e1941fe95
file: tools/qa/script.rs 02fe7be6be7353df8a835f7197903b7c5604eb6221817f353a58c94f1005cd5a

- [ok] one-job-per-file: src/desk/dropping.rs:1 what a drop does to the desk, src/paste.rs:1 what text and paths become for a program, src/hand.rs:1 the hand and the mouse on a window of the Mac.
- [ok] decisions-are-pure: src/paste.rs:29 what a path becomes, or why it is refused, is a function of the path alone.
- [not here] every-effect-behind-a-seam: the change calls no database and no network, and does not open the dropped file; the mouse of the Mac is asked in src/hand.rs:73, outside of the desk, which gets only the place.
- [ok] dependencies-point-one-way: src/desk/dropping.rs:6 dropping uses pace, paste and terminal; src/paste.rs:3 paste uses only std; src/app.rs:466 the app calls the hand and the desk.
- [ok] names-say-what-it-is: src/paste.rs:29 shell_word, Unfit and dropped say it where they are used.
- [ok] types-say-what-it-is: src/paste.rs:18 why a path is refused is an enum; no call passes a bare true or false.
- [ok] no-second-copy: src/desk/dropping.rs:30 the split at a place is found by lies, which clicks through the glass use too, and the path goes through the paste that exists.
- [ok] written-once: src/paste.rs:7 the bare characters stand once; the messages are written once each.
- [not here] units-in-the-name: the one integer added counts refused files, src/desk.rs:143; no time and no size.
- [ok] errors-are-typed: src/paste.rs:18 Unfit is an enum, matched by its cases.
- [ok] nothing-is-dropped-in-silence: src/desk/dropping.rs:53 a refused file is said on the screen, and of several how many; a question, the settings and a program that has ended are said too. Only a window without any terminal, which is closing, takes nothing without a word.
- [not here] secrets-stay-out-of-the-code: the change handles no secret and logs nothing.
- [ok] use-what-the-workspace-holds: src/paste.rs:29 std has no quoting for a shell and no crate of Cargo.toml offers one; a new library for ten lines was not asked for.
- [ok] public-names-only: src/hand.rs:73 only public calls of winit and NSEvent::mouseLocation, which was used before; no code was copied.
- [ok] borrow-before-clone: src/paste.rs:34 one String for each path, made with the length of the path.
- [not here] a-log-answers-what-happened: a drop is a gesture of the operator like a paste, which is not logged either; what fails is said on the screen.
- [not here] a-failure-log-says-what-next: the change logs nothing.
- [ok] logs-hold-no-content: src/desk/dropping.rs:53 nothing is logged, and what is said on the screen does not hold the name of a file.
- [ok] a-test-for-every-behaviour: tests/whole/dropping.rs:30 items 1 to 7, tests/whole/dropping.rs:78 item 10, tests/whole/dropping.rs:110 item 11, src/paste.rs:71 item 2 again, tests/shells/marks.rs:48 item 12. Where the mouse is and the event of the Mac need a real window: tools/qa/script.rs drops real files on real splits.
- [ok] a-test-can-fail: tests/whole/dropping.rs:78 the fixes were broken in five places: no split selected, selected under a question and the settings, refused files not counted, counted on into the next drop, a place left of the window taken as inside. Each made a test fail, as the seven breaks before them did.
- [not here] the-failures-are-tested: the change has no database call and no read. Refused paths, an ended shell and one that has not started are tested, tests/whole/dropping.rs:187.
- [ok] tests-touch-nothing-real: tests/whole/dropping.rs:30 the paths under /tmp are only text and are never opened; tests/whole/dropping.rs:205 zsh runs without its start files and only prints.
- [ok] tests-clean-up-after-themselves: tests/whole/dropping.rs:205 the one process is waited for by output; no file and no folder is made. The files of the QA lie in the home folder of its run, which tools/qa/run.py:253 removes.
- [ok] no-test-is-weakened: tests/whole/main.rs:8 the change only adds tests.
- [ok] say-what-was-tested-and-what-was-not: specs/11_drop_anything.xml:47 the pull request has a part Checked and a part Not checked.
- [ok] done-is-proved: tests/whole/dropping.rs:78 after the last change: patterns 0, tests of the rules 0, format 0, lints 0, tests 0 with 475 passed, advisories 0, the whole QA with full screen 0 with 583 passed. Of the eight speed tests seven passed; memory_stays_inside_its_bounds swings around its limit, on main too, and waits for a decision in issue 11.
- [ok] nothing-left-behind-in-the-code: src/desk/dropping.rs:53 the diff was read; every line belongs to an item of the spec.
- [ok] nothing-left-behind-on-the-machine: specs/11_drop_anything.xml:1 nothing runs on; the previews and logs of the session lie in its scratch folder, which the system clears.
- [ok] the-diff-is-only-the-task: src/app.rs:466 every changed path stands in the files of the spec.
- [ok] no-code-before-an-approved-spec: specs/11_drop_anything.xml:25 all changed files are named; the spec was committed before the code; everything it asks for is there.
- [ok] a-spec-leaves-no-choice-open: specs/11_drop_anything.xml:75 decided while building: with a menu and the settings both open the menu closes and the settings refuse the drop. The other choices are in the spec and in the pull request.
