# Review of 7_written_once

file: src/control.rs c565d1d21c8f0706277804c816792befddca1e3bf09863ec95fa3b8daade4af9
file: src/desk/pointer.rs 62537c628c854619dcde35a0560e9db3be06627835fd4cfc0fc5c65ef82a88ee
file: src/desk/through.rs 4fe9c9a439fb10e980c8dbd05d3e01a3396ed439cb85eb11f2f390e7e2953aad
file: src/menu.rs eb34253c27076e11f48600941d7ae00c6606ce581377315b9bfd922617f53756
file: src/parts.rs 929e4c46a7bda213f27abdfa786fb170fae4c01c2868a2f9d9b18fd877ba861f
file: src/windows.rs a9435da2c50312335ce43d74b0901c96d765a14b9b7c8052d364b80ed5bdb574
file: tests/whole/through.rs 28e905d7ac7128f867cb5526251fc52082b7d48017c5c2685d2e247efd045e14

- [ok] one-job-per-file: src/parts.rs:1 every file keeps the job its first line names; parts already said where the splits lie, and now says which of them is at a place
- [ok] decisions-are-pure: src/parts.rs:145 what lies at a place follows from the place, the splits and the measures of the window, and a test calls it with plain values; there is no new wait, retry or limit
- [not here] every-effect-behind-a-seam: the change adds no call that leaves the process
- [ok] dependencies-point-one-way: src/parts.rs:3 parts now uses layout and src/menu.rs:5 menu now uses control; layout uses neither parts nor desk, control uses neither menu nor sheet, and no edge module changed
- [ok] names-say-what-it-is: src/parts.rs:27 Across is what lies at a place across a window, a Line or a Split; ON and OFF are what a switch says
- [ok] types-say-what-it-is: src/parts.rs:145 it takes the measures of the window as a Layout and not as two numbers beside a third; no function takes a bare true or false that did not before
- [ok] no-second-copy: src/desk/pointer.rs:81 the search for the line and the split stood here and in src/desk/through.rs, and both ask src/parts.rs:145 now
- [ok] written-once: src/control.rs:15 a search finds each of the two words once in src outside of tests
- [not here] units-in-the-name: no integer is added; the place is in pixels, as the sentence above the function says
- [not here] errors-are-typed: no error is made, returned or compared
- [ok] nothing-is-dropped-in-silence: src/windows.rs:131 the loop passes over a window that is closing, as it did over one that is not seen; no data is dropped, a click finds the next window or none
- [not here] secrets-stay-out-of-the-code: the change reads, holds and logs no secret
- [ok] use-what-the-workspace-holds: src/parts.rs:145 the line is found by layout.line_at and the widths by spans, which the crate has
- [not here] public-names-only: one crate; nothing of another crate is copied
- [ok] borrow-before-clone: src/parts.rs:145 one short list of spans for a move of the mouse, as before; the loop over the windows makes one for each window at the place, of which there are at most 64
- [not here] a-log-answers-what-happened: no unit of work is added: a click logs nothing, as before
- [not here] a-failure-log-says-what-next: no warn and no error is added
- [not here] logs-hold-no-content: no log field is added
- [ok] a-test-for-every-behaviour: src/parts.rs:247 the spec's check 1; src/control.rs:339 check 2, with the tests of the menu that were there; tests/whole/through.rs:386 check 3; tests/whole/through.rs:403 check 4
- [ok] a-test-can-fail: tests/whole/through.rs:386 this one and the one at :403 were run before the fix and both failed, for the window that is still closing; every expectation is a window number or a word written in the test
- [ok] the-failures-are-tested: tests/whole/through.rs:347 a program that ignores the hang-up holds its window open during the click; the change adds no call and no read
- [ok] tests-touch-nothing-real: tests/whole/through.rs:370 the windows and their shells are stand-ins in memory; no real path, port or host is named
- [ok] tests-clean-up-after-themselves: tests/whole/through.rs:370 the tests make no folder, file or process; their world is dropped with them
- [ok] no-test-is-weakened: src/control.rs:339 one assertion is added there, two tests in tests/whole/through.rs and one in src/parts.rs; none is taken away or changed
- [ok] say-what-was-tested-and-what-was-not: tests/whole/through.rs:347 the pull request names each gate with its exit code. Not tested: a real window of the Mac that closes during a click, only its stand-in
- [ok] done-is-proved: src/windows.rs:129 after the last change to the code: patterns 0, format 0, lints 0, tests 0 with 407 passed, advisories 0
- [ok] nothing-left-behind-in-the-code: src/menu.rs:5 the menu's own two words are gone; the code is formatted by cargo fmt, with no TODO and no debug print
- [ok] nothing-left-behind-on-the-machine: src/parts.rs:1 made outside the diff: the branch 7_written_once, kept for the pull request, and scratch files in the session's scratch folder, removed before the hand-over. No process is left running
- [ok] the-diff-is-only-the-task: src/windows.rs:129 every changed path is named by the spec, or is an older review whose answers were read again
- [ok] no-code-before-an-approved-spec: src/windows.rs:129 the operator approved issue 7, and specs/7_written_once.xml was committed first on the branch; its four wanted points are there
- [ok] a-spec-leaves-no-choice-open: src/desk/through.rs:110 decided and named in the spec: one function for the line and the split, and src/windows.rs as a file more. The new tests found two faults of a window that is still closing; the issue asks to mend such ones here
