# Review of 11_drop_anything

file: src/app.rs 9674ab1cdf44c33a6608652ed4285615bbc87ce6f51768432df9db10c4b25b5a
file: src/desk.rs 3fc78b509551547556d06a1ed4c8a5df0ecbd9b2deda74239c81f974b581504b
file: src/desk/dropping.rs 82fd167a12ab659ccad8f2d73154b0a34a0e97c39a918752b52bde996aec6fd9
file: src/paste.rs dc079135ad221c2eed21d36014338ee32660247aad90c9b55d052ef088953f5d
file: tests/whole/dropping.rs 8e4863fa138dd49d294426075a9c0bd0d4eaa0bd07c8a730353c28580cad11be
file: tests/whole/main.rs fab150da18745fd14c1f8c3d5b20cc4158a032c5086560a0d0b898b73a90b665
file: tools/qa/run.py 47d873c24011947e1ae2138776fc2560fa5554834fe0765e7b69b17e1941fe95
file: tools/qa/script.rs 0a9189ead6c34d280a673829b3deddcb56a82e7b8ef4843046480d98c856d60d

- [ok] one-job-per-file: src/desk/dropping.rs:1 what a drop does to the desk, src/paste.rs:1 what text and paths become for a program.
- [ok] decisions-are-pure: src/paste.rs:29 what a path becomes, or why it is refused, is a function of the path alone.
- [not here] every-effect-behind-a-seam: the change calls no database and no network, and Draken does not open the dropped file; only the QA makes files, in the home folder of its own run.
- [ok] dependencies-point-one-way: src/desk/dropping.rs:6 dropping uses pace, paste and terminal; src/paste.rs:3 paste uses only std; src/app.rs:465 the app calls the desk.
- [ok] names-say-what-it-is: src/paste.rs:29 shell_word, Unfit and dropped say it where they are used.
- [ok] types-say-what-it-is: src/paste.rs:18 why a path is refused is an enum; no call passes a bare true or false.
- [ok] no-second-copy: src/desk/dropping.rs:43 the path goes through the paste that exists, with its limit and its marks.
- [ok] written-once: src/paste.rs:7 the bare characters stand once; the messages are written once each.
- [not here] units-in-the-name: the app gets no integer from the change; the waits of the QA script go through nap, in milliseconds, and COMES, in seconds, as they did before.
- [ok] errors-are-typed: src/paste.rs:18 Unfit is an enum, matched by its cases.
- [ok] nothing-is-dropped-in-silence: src/desk/dropping.rs:20 each file that is not pasted is said on the screen with why; src/desk/dropping.rs:30 only a window without any terminal, which is closing, takes nothing without a word.
- [not here] secrets-stay-out-of-the-code: the change handles no secret and logs nothing.
- [ok] use-what-the-workspace-holds: src/paste.rs:29 std has no quoting for a shell and no crate of Cargo.toml offers one; a new library for ten lines was not asked for.
- [ok] public-names-only: src/app.rs:465 only the public event of winit is used; no code was copied.
- [ok] borrow-before-clone: src/paste.rs:34 one String for each path, made with the length of the path.
- [not here] a-log-answers-what-happened: a drop is a gesture of the operator like a paste, which is not logged either; what fails is said on the screen.
- [not here] a-failure-log-says-what-next: the change logs nothing.
- [ok] logs-hold-no-content: src/desk/dropping.rs:44 nothing is logged, and what is said on the screen does not hold the name of the file.
- [ok] a-test-for-every-behaviour: tests/whole/dropping.rs:30 items 1 to 7 have tests here, item 2 also in src/paste.rs:71. The line in src/app.rs:465 that hands the event on needs a real window: tools/qa/script.rs:1158 drops real files on real windows, through winit.
- [ok] a-test-can-fail: tests/whole/dropping.rs:134 the code was broken in seven places: the rain eats the drop, the rain goes on, always to the front, no look at a question, none at the settings, no space, a bare dollar. Each made a test fail, the last one src/paste.rs:71.
- [not here] the-failures-are-tested: the change has no database call and no read. Refused paths, an ended shell and one that has not started are tested, tests/whole/dropping.rs:144.
- [ok] tests-touch-nothing-real: tests/whole/dropping.rs:30 the paths under /tmp are only text and are never opened; tests/whole/dropping.rs:162 zsh runs without its start files and only prints.
- [ok] tests-clean-up-after-themselves: tests/whole/dropping.rs:162 the one process is waited for by output; no file and no folder is made. The files of the QA lie in the home folder of its run, which tools/qa/run.py:253 removes.
- [ok] no-test-is-weakened: tests/whole/main.rs:8 the change only adds tests.
- [ok] say-what-was-tested-and-what-was-not: specs/11_drop_anything.xml:47 the pull request has a part Checked and a part Not checked.
- [ok] done-is-proved: tests/whole/dropping.rs:30 format, lints, patterns, rules tests and audit ended with 0 on the final code; 473 tests passed; the speed suite passed 8 of 8 on a release build of the same code
- [ok] nothing-left-behind-in-the-code: src/desk/dropping.rs:1 the diff holds only files the spec names, the spec itself and its line in history.xml.
- [ok] nothing-left-behind-on-the-machine: specs/11_drop_anything.xml:1 nothing runs on; the previews and logs of the session lie in its scratch folder, which the system clears.
- [ok] the-diff-is-only-the-task: src/app.rs:465 every changed file is named by the spec.
- [ok] no-code-before-an-approved-spec: specs/11_drop_anything.xml:25 all changed files are named; the spec was committed before the code; everything it asks for is there.
- [ok] a-spec-leaves-no-choice-open: specs/11_drop_anything.xml:75 decided while building: with a menu and the settings both open the menu closes and the settings refuse the drop. The other choices are in the spec and in the pull request.
