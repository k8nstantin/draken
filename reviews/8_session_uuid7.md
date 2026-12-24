# Review of 8_session_uuid7

file: Cargo.lock 6ef15d457598edeab370fd6664a420426bd5d02ce180cde0cf7f314bcff0cf37
file: Cargo.toml 3f3297ac35b45c793245b9c788ca3baaf9ffa26cc5109b8469018eb6e60786ef
file: src/app.rs fafc1afc3916306fe2f9a4a1e098079a531cbf2cbba40639aabafdc70c1e8408
file: src/desk.rs d3ea6c79a78f8c23fb69892d1a52628f52a24cf7fb0f582fa6aa7c12fef10998
file: src/desk/asking.rs ba3ca7369ff3241089dc2e8d5b7f4178a3f95fd798db6fd968850016f357df91
file: src/desk/shells.rs bf18b9a02891c584d84b0f2c5056d79038f0c61cbbd4bf817d29c0afdbfa260f
file: src/mac.rs 9dd13ebda11b9e2d5748e29c4c78985387f633de43f04c5a386f929d3e9b0294
file: src/main.rs d6515dd5e0b0d983a678f0b058d632afe339a4d64a733276c419b5ace1a02eb0
file: src/outside.rs 7145910174c2b47ba6c578e8589096554d21a78534b7485d53fd46538d68b433
file: src/saving.rs 984ecba74a98a84f4670f7dbc53d3667afd2c968f4f8fe07a69add68d8c36836
file: src/terminal.rs 4be4c26e2b61673f7e76eea0dc6453b143e78513486b25cba0564d48ede8a5ce
file: tests/budgets/live.rs fe722661ee784663483396fb4a5abccafe87745016abceaa77d58b55c8aa7545
file: tests/whole/agents.rs 82ac55023a74e7c8e6f44ad2d6806d37f0a6e254f0c3b809e76b8fe4c278ca91
file: tests/whole/closing.rs 59f2375bcb1214d6b86cd0d662be32d4ceada711bad8d54f28eebe9e07d47560
file: tests/whole/fire.rs 51d93dcb029d174466689ef7475c1d5bb3c5c48ea539d495099e2fa48572dc83
file: tests/whole/frames.rs 9dd61a3cdb0961f8e05c634f1b2a7a19cf0226c3bd28f75d929f58f0b34f2507
file: tests/whole/glass.rs ca7e8eac86e0ba58e4da53b1f26ce86428531c210c2cb039c3a29e69983e5fc9
file: tests/whole/laying.rs 66bfba17fcc53f79eec54e605edf5d40d1cb58765c71012356a4ca55d3549fcb
file: tests/whole/logging.rs 1c56d0f5c508c2e55023eb87c0f830150baa7da274d16a0ddd177cc9cc129a93
file: tests/whole/main.rs 67eac69f77e8dd18bf847436f77414815bafda9b157702de589be9d4223c0b47
file: tests/whole/menu.rs 6bcbb835c2fce8b788673b52ed73f4da2dba7fda84228188c08b3fe80443d57f
file: tests/whole/naming.rs 935bc164ee71caf8b82e6752619aeeabbca80c44dce516960a344fab8ccf78e5
file: tests/whole/old_lines.rs f2d7b8f9c289127d407c22ac580eace6df0095f8facc635c688a6f9d5c738a70
file: tests/whole/panel.rs 4177bb456370a8dad67c3cf3944e9437b30356326a704eb77366d768e0dc5a55
file: tests/whole/picture.rs 06b511ac9a5d15db849fcb36a8741551d88eaaa5d8692610c4116808d0810e31
file: tests/whole/rightclick.rs f4868f939c4a9d75e3676225a8367eb3f4e06567b8860acc98e3d1f6c7cce654
file: tests/whole/settings.rs a77d6b0fde49e09ea712c7f9ef34e3f621d1e83c375326ef023826939e0597ae
file: tests/whole/signs.rs 4b251428aae9e434d4e9b603877bff9c2e4cd60dc19b1013d94db9540cfc175f
file: tests/whole/splits.rs c86daa9d4a844cd879b3a0144ef4cf0ca5fe796873a6ef14c06dde84c4c7b084
file: tests/whole/stack.rs 710dc516dc9258ee12c0cf43ba13049ce745e5e88dc3b9ec487c4f8108adb4e2
file: tests/whole/support/chip.rs f11ab5a3c0f42ac2c3027e394f3f1f40ca4db4958d1da3ecd978c14cc948f998
file: tests/whole/support/mod.rs 9bf2c1f835ddb5ccf893dc1c0f034984a3d4535107bba164e718c03aab546b90
file: tests/whole/support/page.rs 922c510c7d271f4203b36396c343d1a82eca265b437bb79c234e247f1c2f0901
file: tests/whole/support/several.rs 379555f682f17d587b21b0c256bb0cf78a98b8496b85cf5dcd22a35d71e7cf17
file: tests/whole/support/table.rs 9832fcbf503fc046acc27bd75b4b214ff0c3ac3c4d2f469fb6bed9f58bb7e301
file: tests/whole/support/text.rs a24318761f4df19e863a59c2ecaa1cb30705189232cc4b77bd53d34a35938bba
file: tests/whole/support/world.rs 71f7a37beefda51ca7910fb7fbe5c39f6d9729eb2be7a136c81da885ac257926
file: tests/whole/through.rs 28e905d7ac7128f867cb5526251fc52082b7d48017c5c2685d2e247efd045e14
file: tests/whole/trouble.rs 9c3d0c44c48e4660c2b84994201f1833c267fdf26ede63313f8983929e51d291
file: tests/whole/typing.rs cb55bc48d5dd3da6cb4bd8bf38832f33de0009aeff33372104883664e2b240cb
file: tests/whole/windows.rs 51c3da8431e5621b4931962daf5eb871f1b00bc0f95be4c551454901060ba0a7

- [ok] one-job-per-file: src/saving.rs:1 every file keeps the job its first line names; saving still writes a text into a file, and asks the Mac for the day alone now
- [ok] decisions-are-pure: src/saving.rs:76 the name of a file follows from the session and the folder, and a test gives both; the desk takes the uuid from src/desk.rs:65 and reads no clock and no chance itself
- [ok] every-effect-behind-a-seam: src/desk.rs:65 the uuid comes in beside chance, and the tests put a count in its place; saving goes through Outside as before
- [ok] dependencies-point-one-way: src/mac.rs:24 what makes a uuid is in mac, the edge, and src/main.rs:137 hands it in; the core uses only the type of the library
- [ok] names-say-what-it-is: src/terminal.rs:62 session is the word of the issue; new_session makes one, and today answers the day
- [ok] types-say-what-it-is: src/terminal.rs:62 a session is a Uuid and not a string; Terminal::new takes it in one pair with the ticket, two different types
- [ok] no-second-copy: src/desk/shells.rs:72 the uuid is asked for in one place, where a terminal opens, and taken over in one, where its shell starts again
- [ok] written-once: src/saving.rs:76 the shape of the name stands here alone; the README shows an example of it
- [not here] units-in-the-name: no integer is added in src
- [ok] errors-are-typed: src/saving.rs:26 today gives the same typed errors as before, one when the program cannot run and one when it says nothing
- [ok] nothing-is-dropped-in-silence: src/saving.rs:15 the name of a folder is cut at 200 bytes, as before, and since issue 12 each white space in it is an underscore; the text is written whole or not at all
- [not here] secrets-stay-out-of-the-code: a uuid is a name and no secret; it is in the name of the file and in no log line
- [ok] use-what-the-workspace-holds: src/mac.rs:24 the uuid is made by the library that is in Cargo.lock already, not by hand
- [ok] a-new-dependency-is-the-operators: Cargo.toml:21 uuid was in Cargo.lock by notify-rust; the operator approved issue 8, which names it. Cargo.lock gains no package, only the line that draken uses it
- [ok] dependencies-are-audited: Cargo.toml:21 cargo audit ran on this Cargo.lock and exited with 0; its one warning, ttf-parser is unmaintained, was there before
- [ok] the-documentation-was-read: src/mac.rs:265 version 1.30.0 promises that the uuids of one process are ordered by when they were made, and a test pins it for a thousand in a row, as numbers and as names
- [ok] public-names-only: src/mac.rs:24 Uuid::now_v7 is a public function of the library; no code is copied
- [not here] borrow-before-clone: no loop is added, and a uuid is 16 bytes that are copied
- [not here] a-log-answers-what-happened: no unit of work is added; a saved text is logged as before
- [not here] a-failure-log-says-what-next: no warn and no error is added
- [not here] logs-hold-no-content: no log field is added
- [ok] a-test-for-every-behaviour: tests/whole/closing.rs:68 the spec's check 1; :81 check 2; src/saving.rs:186 checks 3 and 4, with an underscore for the space since issue 12; :254 check 5; src/mac.rs:265 check 6; src/saving.rs:242 check 7; check 8 is said below
- [ok] a-test-can-fail: tests/whole/closing.rs:81 four things of this issue were broken on purpose in a copy, one at a time, and the tests caught each: a new uuid for a new shell, one uuid for all, not of version 7, no uuid in the name
- [ok] the-failures-are-tested: src/saving.rs:242 a text that cannot be written whole leaves no file; tests/whole/closing.rs:244 saving fails and hangs as before
- [ok] tests-touch-nothing-real: src/saving.rs:186 the files lie in a folder made for the test under the Mac's folder for passing things
- [ok] tests-clean-up-after-themselves: src/saving.rs:180 the folder of each test goes with its Drop, also when the test fails
- [ok] no-test-is-weakened: src/saving.rs:271 the test of the day and the time asks for the day alone, as the time is not used any more; the names of files expected in :186, :242 and :254 are the new ones, with underscores since issue 12; no other assertion is changed and none is taken away
- [ok] say-what-was-tested-and-what-was-not: tests/whole/closing.rs:68 the pull request names each gate with its exit code. Check 8 was done with the real core, real zsh, real files and the real clock but without a window, as the Mac let no program press the keys of the app; the app itself was only started. Cmd-S in the window is for the operator to try
- [ok] done-is-proved: src/saving.rs:76 after the last change to the code: patterns 0, format 0, lints 0, tests 0 with 412 passed, advisories 0, and the 8 speed tests of the release build 0
- [ok] nothing-left-behind-in-the-code: src/saving.rs:26 the time of day and its struct are gone, as nothing uses them; the code is formatted by cargo fmt, with no TODO and no debug print
- [ok] nothing-left-behind-on-the-machine: src/mac.rs:24 made outside the diff: the branches 7_written_once and 8_session_uuid7, kept for the pull requests, and target/bundle/Draken.app, built anew and not installed; the scratch folder with a copy of the code and a home folder of its own is removed before the hand-over. No process is left running
- [ok] the-diff-is-only-the-task: src/desk.rs:65 every changed path is named by the spec, or is an older review whose answers were read again
- [ok] no-code-before-an-approved-spec: src/desk.rs:65 the operator approved issue 8, and specs/8_session_uuid7.xml was committed first on the branch; its five wanted points are there
- [ok] a-spec-leaves-no-choice-open: src/desk.rs:65 decided and named in the spec: the uuid comes in through Ways and not through Outside, and a shell started again in the same split is the same session
