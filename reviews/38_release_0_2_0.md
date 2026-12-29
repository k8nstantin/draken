# Review of 38_release_0_2_0

file: Cargo.lock 13f2569eb7ebe0539525e4f4571d8b755c310bc67ff518bde94ab93a9954e612
file: Cargo.toml c5a6a2e0f3b68685a29b083801f2aca62fd779d9e78ccd9f3402fb543a9c2588
file: docs/pictures/film.gif 9f8d3d6205a37d661debf3ebaf4b6771b21ef52c9af899c41fd9195acf177d91
file: tools/pictures/draw.py b1e3acf563dbb549e7e2f4c5bdb73200041d98a2cff448e7de863b95cad7fc22
file: tools/pictures/encode.swift 0715c3cb004d2127b55559c4430392cd2df1ee394b0f331b152bfb2488b14b45
file: tools/pictures/film.py 883070da50b49b6ac2d0839b82ffa7bb3a2ed30a9bf9b6b55173efd5e295a690
file: tools/pictures/film.rs eda97aef74e539b0cfa3cd9d8ad6e9737be304bcf42a351c1a2b57628c728bc9
file: tools/pictures/main.rs 6e167bc2268b8fc99d6ee09a57445a3853b96a664b8e52d7e200bd8620635910
file: tools/pictures/programs.rs 77e0b47fac4904fc1e808d37ec5d727ba8aa0e0c01b1311510c5bb242999e1cc
file: tools/pictures/story.rs 313581b7d11864c89d5179e6a2a0dca297258adeb2a431fb8564e818bab45c56

- [ok] one-job-per-file: tools/pictures/story.rs:1 story.rs holds the scenes, film.rs:1 is what they are told with, programs.rs:1 the text of the made-up programs, encode.swift:1 makes files of the pictures, film.py:2 runs the others
- [ok] decisions-are-pure: tools/pictures/programs.rs:53 what a program shows is a function of the time alone; the story waits on the clock of the test desk; no test calls these, they are a tool, and the film came out the same to the byte when it was drawn again
- [not here] every-effect-behind-a-seam: there is no database and no network; the tool writes to a pipe and to files
- [ok] dependencies-point-one-way: tools/pictures/story.rs:7 story.rs uses film.rs, that uses programs.rs and main.rs, and main.rs starts the story; film.rs and story.rs used each other at first, and that was changed. As with the pictures, the tool uses Draken from outside and nothing in src knows of it
- [ok] names-say-what-it-is: tools/pictures/film.rs:46 Terminal, Runs, Task, Short, glide, roll_to, click_drum, away, call, over_line and lay each have their sentence where the name alone is not enough
- [ok] types-say-what-it-is: tools/pictures/film.rs:156 a terminal of the film has a type; what stays is the opacity beside the size of the letters, two f32, called once in this file, as Window::new of the pictures has it
- [ok] no-second-copy: tools/pictures/draw.py:39 laying the program out became one function that both commands call; the windows, the drum and the desktop of main.rs are used and not copied
- [ok] written-once: tools/pictures/encode.swift:13 the size and the pace of the film stand here and at the top of film.rs, which are two languages; a size that differs stops the encoder at once. The version of the title is read from Cargo.toml. The order of the database agent stands twice in programs.rs, at its work and above its question
- [ok] units-in-the-name: tools/pictures/film.rs:40 times are called secs, bitsASecond and picturesASecond say theirs, MOST_GIF_BYTES too; places say points in their sentence
- [ok] errors-are-typed: tools/pictures/encode.swift:22 a tool that cannot go on stops with its words; no error is compared by its text
- [ok] nothing-is-dropped-in-silence: tools/pictures/film.rs:231 a program with more lines than its terminal has rows shows the last ones, as a terminal does, and the spec says so; the GIF takes every third picture, and the encoder prints both counts
- [not here] secrets-stay-out-of-the-code: there is no secret; every word, path and number of the programs is made up
- [ok] use-what-the-workspace-holds: tools/pictures/programs.rs:250 the numbers that look like chance are made by hand, five lines, because they have to be the same in each run; the film and the GIF are written by the libraries of the Mac
- [ok] public-names-only: tools/pictures/film.rs:24 it uses the public names of Draken, and the support of the tests by its path
- [ok] borrow-before-clone: tools/pictures/film.rs:422 each picture copies the desktop once, 37 MB, because eight threads lay eight pictures at the same time; the bytes of a picture are made with their capacity
- [ok] a-log-answers-what-happened: tools/pictures/film.py:44 it says how long the film is, how many pictures both have, and the size of each file
- [ok] a-failure-log-says-what-next: tools/pictures/film.py:37 it says which of the two programs ended how, below the words of that one; the old files stay
- [ok] logs-hold-no-content: tools/pictures/film.py:44 names, counts and sizes alone
- [ok] a-test-for-every-behaviour: specs/38_release_0_2_0.xml:1 no automatic test, as the spec says: the version by cargo metadata and the staged app, the film by stills of every scene, the pictures of the README by checksum, the 40 checks of the looks
- [not here] a-test-can-fail: there is no new test
- [ok] the-failures-are-tested: tools/pictures/film.py:36 that the film is not taken when the drawing stops was seen, when a menu did not open; that it is not taken when the encoder stops was read in the code and not tried
- [not here] tests-touch-nothing-real: there is no new test; the film is drawn in a made-up world of the tests
- [not here] tests-clean-up-after-themselves: there is no new test
- [not here] no-test-is-weakened: no file under tests changed
- [ok] say-what-was-tested-and-what-was-not: README.md:7 the notes of the release and the pull request name what was not tried: a second screen, a real click on the icon in the Dock, a click on a day of See history; and that the whole QA ran on the code before its version changed
- [ok] done-is-proved: Cargo.toml:3 after the last change, at 09:45: patterns 0, format 0, lints 0, tests 0 with 806 passed, advisories 0, the film 0, the pictures 0 and the same, the looks 0 with 40 passed. The staged app was built at 08:31 from the same src
- [ok] nothing-left-behind-in-the-code: tools/pictures/film.py:42 git diff holds the version, the README, the GIF, the tool, the specs and the reviews; what the two films before this one needed and it does not is out again, searched by name
- [ok] nothing-left-behind-on-the-machine: tools/pictures/film.py:18 target/film/draken.mp4 stays for the release, target/film/draken_68_seconds.mp4 is the first film and target/film/draken_take_3.mp4 an older one, draken_take_4.mp4 the one that was published first, draken_take_5.mp4 a copy of this one, draken_linkedin_take_5.mp4 the same with a silent sound track under a name that no player has open, all for the operator, target/pictures so that the next drawing is short, target/bundle/Draken.app is the staged app; git ignores all of it. Nothing runs
- [ok] the-diff-is-only-the-task: specs/38_release_0_2_0.xml:1 every changed path is named there, or is a spec or a review
- [ok] no-code-before-an-approved-spec: specs/38_release_0_2_0.xml:1 it was committed before the code; draw.py was once changed before the spec named it, the hook said so, and it was undone, named and made again
- [ok] a-spec-leaves-no-choice-open: tools/pictures/story.rs:31 decided while building: which programs run, the names and the words of the agents, the words of the titles, seven terminals, a click on the icon in the Dock said in words where the drum is called with nothing on the screen, because the film shows no Dock, and that the picture of the splits stands below the film in the README. The order to hide the last window is carried out by the story as src/together.rs does it, because the desk of the tests has no windows around it
