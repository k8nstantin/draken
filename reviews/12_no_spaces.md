# Review of 12_no_spaces

file: src/saving.rs 984ecba74a98a84f4670f7dbc53d3667afd2c968f4f8fe07a69add68d8c36836

- [ok] one-job-per-file: src/saving.rs:1 the file keeps the job its first line names: it writes the text of a terminal into a file
- [ok] decisions-are-pure: src/saving.rs:76 the name follows from the session and the folder alone, and a test gives both; there is no new wait, retry or limit
- [not here] every-effect-behind-a-seam: the change adds no call that leaves the process; only the name given to the calls that were there is another
- [ok] dependencies-point-one-way: src/saving.rs:9 no use line is added or changed
- [ok] names-say-what-it-is: src/saving.rs:18 GAP is what stands between the parts of a name, and it is the only new name
- [ok] types-say-what-it-is: src/saving.rs:18 the gap is a char; no function is added and none takes another argument than before
- [ok] no-second-copy: src/saving.rs:84 the white space is replaced in this one place
- [ok] written-once: src/saving.rs:18 the underscore is written here once and used by name at :84, :90 and :99; only the expected names in the tests write it out
- [not here] units-in-the-name: no integer is added
- [not here] errors-are-typed: no error is made, returned or compared that was not before
- [ok] nothing-is-dropped-in-silence: src/saving.rs:84 each white space becomes one underscore and none is left out; the cut at 200 bytes is as before, and the text itself is not touched
- [not here] secrets-stay-out-of-the-code: the change reads, holds and logs no secret
- [ok] use-what-the-workspace-holds: src/saving.rs:84 what white space is, is asked of char::is_whitespace of std
- [not here] public-names-only: one crate; nothing of another crate is copied
- [ok] borrow-before-clone: src/saving.rs:82 the loop fills the one String it filled before, and allocates nothing more
- [not here] a-log-answers-what-happened: no unit of work is added; a save is logged as before
- [not here] a-failure-log-says-what-next: no warn and no error is added
- [not here] logs-hold-no-content: no log field is added
- [ok] a-test-for-every-behaviour: src/saving.rs:186 the spec's checks 1 and 2; :210 check 3; :221 check 4; :254 check 5
- [ok] a-test-can-fail: src/saving.rs:210 with a space as the gap this test and those at :186, :221 and :254 were run and all four failed; every expected name but the cut one is written out in the test
- [ok] the-failures-are-tested: src/saving.rs:242 a text that cannot be written whole leaves no file, as before; the change adds no call and no read
- [ok] tests-touch-nothing-real: src/saving.rs:166 the files lie in a folder made for the test under the Mac's temporary folder; the paths under /Users/me are only names and are never opened
- [ok] tests-clean-up-after-themselves: src/saving.rs:180 the folder of each test goes with its Drop, also when the test fails
- [ok] no-test-is-weakened: src/saving.rs:192 the expected names have underscores now, and the order of two of them turned because _ sorts after the dot; no assertion is taken away and two tests are added
- [ok] say-what-was-tested-and-what-was-not: src/saving.rs:210 the pull request says it: Cmd-S in the window of the app was not pressed with this change, and signs such as brackets and quotes in the name of a folder stay
- [ok] done-is-proved: src/saving.rs:84 after the last change to the code: patterns 0, tests of the rules 0, format 0, lints 0, tests 0 with 412 passed, advisories 0 with the one allowed warning, and the 8 speed tests of a fresh release build 0, one at a time as tests/budgets/main.rs says. Run alone, the test of the memory went over its 75 MiB in some runs, also on the build of before this change
- [ok] nothing-left-behind-in-the-code: src/saving.rs:84 git diff holds the name, its tests and the example in the README; no TODO and no debug print
- [ok] nothing-left-behind-on-the-machine: src/saving.rs:1 made outside the diff: issue 12 and the branch 12_no_spaces, both kept. A second worktree with its branch, an unfinished wider version and the scratch files were removed; no process is left running
- [ok] the-diff-is-only-the-task: src/saving.rs:18 every changed path is named by the spec, or is an older review whose answers were read again
- [ok] no-code-before-an-approved-spec: src/saving.rs:18 the operator ordered the fix, and specs/12_no_spaces.xml was committed before the code; its four wanted points are there
- [ok] a-spec-leaves-no-choice-open: src/saving.rs:84 the underscore, and one for each white space, are both in the spec; nothing else was decided while building
