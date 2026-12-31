# Review of 43_menu_letters_of_a_new_window

file: src/desk/moving.rs f6c21c8c434108bdabb78a8f116a21e0dee5dc2f86e818634ca8a28d4877ff9e
file: tests/whole/called_taken.rs b5e2ceaf700807bcfafd84600111cacbdd31e367a5bebdf87cab50798d58b0ed
file: tests/whole/support/several.rs f7c73581ef00c05f13a7d39418b6e83406fa42489d3cd0d093a9d525eb9aef92

- [ok] one-job-per-file: src/desk/moving.rs:254 moving.rs hands terminals from one window to another, called_taken.rs tests what is taken from the drum, several.rs is Draken with several windows for the tests; no job was added
- [ok] decisions-are-pure: src/desk/moving.rs:254 nothing is decided by the new line; the scale comes with the cargo
- [not here] every-effect-behind-a-seam: there is no database and no network, and the change calls nothing outside the process
- [ok] dependencies-point-one-way: src/desk/moving.rs:254 set_letters belongs to the same desk; no use line changed
- [ok] names-say-what-it-is: tests/whole/support/several.rs:48 on_screen, scale and letters_of_menu each have their sentence
- [ok] types-say-what-it-is: tests/whole/support/several.rs:48 on_screen takes the settings and the scale, two different types; the size of a letter is [f32; 2] as in the layer it is read from
- [ok] no-second-copy: src/desk/moving.rs:254 the function that Desk::resized uses is called; new in several.rs calls on_screen
- [ok] written-once: tests/whole/called_taken.rs:212 the sizes 8 by 17 and 17 by 35 are what the test expects, and stand there alone as plain values
- [ok] units-in-the-name: tests/whole/support/several.rs:48 scale is pixels for a point, as its sentence says and as the name is used everywhere in the desk
- [not here] errors-are-typed: the change makes no error
- [ok] nothing-is-dropped-in-silence: src/desk/moving.rs:254 set_letters empties the stock of drawn letters, and the window has drawn none yet
- [not here] secrets-stay-out-of-the-code: there is no secret near it
- [ok] use-what-the-workspace-holds: src/desk/moving.rs:254 the function that was there is used, nothing is written by hand
- [not here] public-names-only: no other crate is touched
- [ok] borrow-before-clone: src/desk/moving.rs:254 the letters are made once for a window that opens, in no loop
- [not here] a-log-answers-what-happened: no unit of work was added; the opening of a window is logged as before
- [not here] a-failure-log-says-what-next: the change can not fail and logs nothing
- [not here] logs-hold-no-content: the change logs nothing
- [ok] a-test-for-every-behaviour: tests/whole/called_taken.rs:212 item 1 has the test the_menu_of_a_window_that_opened_for_a_hidden_one_has_letters_for_its_screen; the bar, the messages and the settings are drawn with the same letters and are not measured on their own
- [ok] a-test-can-fail: tests/whole/called_taken.rs:212 without the line it was run and failed at 2 pixels for a point: 8 by 17 in place of 17 by 35
- [not here] the-failures-are-tested: there is no call to a database and no read
- [ok] tests-touch-nothing-real: tests/whole/support/several.rs:48 the windows, the files and the clock are those of the made-up world of the tests
- [ok] tests-clean-up-after-themselves: tests/whole/support/several.rs:48 the test makes no folder, no file and no process
- [ok] no-test-is-weakened: tests/whole/support/several.rs:48 no assertion was taken away; Several::new opens at 1 pixel for a point as before
- [ok] say-what-was-tested-and-what-was-not: specs/43_menu_letters_of_a_new_window.xml:1 the hand-over says that the look on a real screen was not seen and that the whole QA was not run, which only the operator orders
- [ok] done-is-proved: src/desk/moving.rs:254 after the last change to the code, at 20:36: patterns 0, format 0, lints 0, tests 0 with 807 passed; advisories 0 at 20:34, and no library changed since
- [ok] nothing-left-behind-in-the-code: src/desk/moving.rs:254 git diff holds the line with its comment, the test, the scale of the test screen, the spec and this review
- [ok] nothing-left-behind-on-the-machine: specs/43_menu_letters_of_a_new_window.xml:1 copies and logs lie in the scratch folder of the session; the staged app lies in target/bundle, and nothing was installed
- [ok] the-diff-is-only-the-task: specs/43_menu_letters_of_a_new_window.xml:1 every changed path is named there, or is a spec or a review
- [ok] no-code-before-an-approved-spec: specs/43_menu_letters_of_a_new_window.xml:1 it was committed before the code, and the operator ordered the fix
- [ok] a-spec-leaves-no-choice-open: tests/whole/called_taken.rs:212 decided while building: the test names the sizes as plain numbers and asks them of both windows
