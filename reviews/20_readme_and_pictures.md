# Review of 20_readme_and_pictures

file: docs/pictures/menu.png c87a40e706a0de14f45ed4cc47060d12c40d16ccf724f1820ada62d6df130a12
file: docs/pictures/save.png 5dc666ee965a65b813d5deac3f3bf75d8e2ec4e35579b639db4ac0703d2fa50e
file: docs/pictures/see-through.png ad53dc273d1ae13350a34f0808fb5e8689ea6c3ec51f4ad2ad499bcde8090c66
file: docs/pictures/settings.png 8680523df83faaf4badf288a647928725073b7b47592ca063ec800a361f28116
file: docs/pictures/splits.png 0a4d564b85d7dfa879824b56f49dea39488f15d200ed76332954136445c67dc0
file: tools/pictures/agent.txt 16a4dd8fb1e64b3e912907d0c396cc58e63f841023b857f0829ccb73fdea0a78
file: tools/pictures/builder.txt 52207bb0e08f287f2233cf1dcd42546e470c4d6271c4f317662c7d9fee67d6e9
file: tools/pictures/code.txt 336c3b07dee6efdf39bee95665e2439c94ebee766ec32fd1852444059d685e12
file: tools/pictures/draw.py d8541049a18174ab4fd6be5b17ac7aef979bce648c37e360b3463ae75de34769
file: tools/pictures/logs.txt 0f252c16b300cadca3d72b123d1de46ce22fa8c1f91905246b81ab7de29161e3
file: tools/pictures/main.rs 9a02a9fc4fa5a55f32fc70f9459427a094aafd31d96ec660f5f462b16e9335db
file: tools/pictures/reviewer.txt 760af4f6753d6a4fa89a5d58d26d87e499edeb11c476796c8e1f84a60d014aa4
file: tools/pictures/tests.txt 7ba2fafec00620339024a1964d8b2d54b65ab868e850a1981152880be14e8689

- [ok] one-job-per-file: tools/pictures/main.rs:1 it draws the pictures; draw.py builds and runs it; each text file is the screen of one terminal
- [not here] decisions-are-pure: the program draws five pictures in a row; it waits for nothing outside, tries nothing again and chooses nothing
- [not here] every-effect-behind-a-seam: there is no database and no network
- [ok] dependencies-point-one-way: tools/pictures/main.rs:17 the program uses Draken and the support of the tests; nothing in src knows of it
- [ok] names-say-what-it-is: tools/pictures/main.rs:216 alone lays one window on the ground, outside is how far a place is from a window, mix blends two colours; each has its sentence
- [ok] types-say-what-it-is: tools/pictures/main.rs:113 the opacity and the size of the letters stand side by side as two f32, called five times in this file with 0.3 to 0.85 and 14 or 15; no bare true or false
- [ok] no-second-copy: tools/pictures/main.rs:216 the four windows that stand alone share alone, and all five share Window and Ground
- [ok] written-once: tools/pictures/draw.py:20 the five names stand here and in main.rs, which are two languages; sips stops draw.py when one differs
- [ok] units-in-the-name: tools/pictures/main.rs:156 the time is called secs; the sizes say pixels or points in their name or their sentence
- [ok] errors-are-typed: tools/pictures/main.rs:93 the canvas hands on the Error of Draken; a tool that cannot go on stops with its words
- [ok] nothing-is-dropped-in-silence: tools/pictures/main.rs:167 a line below the last row of the window would not be drawn, and nothing says so; all five pictures were looked at and hold their whole text. A line that is too wide stops the program
- [not here] secrets-stay-out-of-the-code: there is no secret; the session is made up
- [ok] use-what-the-workspace-holds: tools/pictures/main.rs:276 the BMP is written by hand, 18 lines, because no library of Draken writes pictures; sips of the Mac makes the PNG
- [ok] public-names-only: tools/pictures/main.rs:9 it uses the public names of Draken, and the support of the tests by its path
- [not here] borrow-before-clone: no loop over data that has to be fast; the glass is one shared pointer
- [ok] a-log-answers-what-happened: tools/pictures/draw.py:55 one line for each picture that was replaced
- [ok] a-failure-log-says-what-next: tools/pictures/draw.py:27 it names the program that failed and shows the end of what that said
- [ok] logs-hold-no-content: tools/pictures/draw.py:55 only the names of the pictures
- [ok] a-test-for-every-behaviour: specs/20_readme_and_pictures.xml:1 no automatic test: the keys were compared with src/commands.rs, the claims were read in the code, the links were checked, and the pictures were looked at
- [not here] a-test-can-fail: there is no new test
- [not here] the-failures-are-tested: no database and no read from outside; that draw.py leaves the old pictures when the drawing fails was read in the code and not tried
- [not here] tests-touch-nothing-real: there is no new test; the program draws in a made-up world of the tests
- [not here] tests-clean-up-after-themselves: there is no new test
- [not here] no-test-is-weakened: no test is touched
- [ok] say-what-was-tested-and-what-was-not: README.md:20 the pull request says what was checked, that one speed test failed once, and that the QA was stopped
- [ok] done-is-proved: tools/pictures/main.rs:50 on the branch made from main: patterns 0, tests of the rules 0, format 0, lints 0, tests 0 with 430 passed, advisories 0. Speed tests: 7 of 8 on the first run, 8 of 8 on the second. The QA in windows was stopped by order of the operator and is not counted
- [ok] nothing-left-behind-in-the-code: tools/pictures/draw.py:1 git diff holds the README, the pictures, their tool, the spec and this review
- [ok] nothing-left-behind-on-the-machine: tools/pictures/draw.py:18 target/pictures stays and is ignored by git, so that the next drawing is short; the scratch checkout goes
- [ok] the-diff-is-only-the-task: specs/20_readme_and_pictures.xml:20 every changed path is named there, or is a spec
- [ok] no-code-before-an-approved-spec: specs/20_readme_and_pictures.xml:19 it was committed in 5cde4a8, before the page and the tool
- [ok] a-spec-leaves-no-choice-open: tools/pictures/main.rs:61 decided while building: the question on quitting is asked of the desk directly, because the key goes by way of the app; the window of the menu is 40 points higher, so that the longer menu fits
