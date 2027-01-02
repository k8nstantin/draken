# Review of 45_answer_an_agent

file: android/app/src/main/assets/deck.js e4f55b8e250f4c86cdecaa2259d9de521385ebf9c638ce2843cf649e82e2c8a0
file: android/app/src/main/assets/drumtalk.js 3f510d6d364460f617e10c26605bfdfcfd4b0eb3ffbd7cc1692752a009256275
file: android/app/src/main/assets/means.js a74bc1d838ecb718799398a4b2d65f72afe51f94ec8c2ab420b4465184c94a83
file: android/app/src/main/assets/page.css eecf92bf5335a8cba18b436587696490a0b32329602fabd9f8a2f2fedb6d6a80
file: android/app/src/main/assets/screen.js 744b6e8a7c1f00795fd32aaa42be72297bae0bde717e06f635e208fbc8b7524f
file: android/app/src/main/assets/sending.js 0b98464d47cb448dc43ba86bc946bfe7a92365ca1d519d0c8c5ecd20e7106b60
file: android/app/src/main/assets/talk.js f8d1923d6c87cad5b33d7c83582b232520c34515527d169dfe63212b306644f3
file: android/app/src/main/assets/terminal.js 2bd9fb9464673691729844f82bc8f3e01ca58d7d426ac662d3edf8c1666dd135
file: android/app/src/main/assets/touch.js d436026e6d05f4dfbda6fd82c3b3bd165592a3c7854abdff5ebe815c542e8303
file: docs/phone/install.js be86222de4b2d1ea5b0b0605f34330d72140001b7b5fe056b6651c91728185c4
file: src/desk/phone.rs 07d3ba8bfcd92a7d09603bf53393cbdfe22f07d6c282f2da5dd3b3e9f12e8343
file: src/desk/remote.rs 8bde201dad5acb947e63a0b22f1202b5fcfa89e547b57110c0b8727d5ab9a3df
file: src/phone.rs 42f038e0ed0f6a581971132f9da663adba1d5b714896b6a39c5b3ff7dcda3772
file: src/phone/ask.rs 1a26bdd262100f9fd6756a637ac0059c416012437d1beb74c08570baa9567c12
file: src/phone/devices.rs cbce97cdd9100b08ebbd820f960186f0b8451308a3699f0c9b42712145a09c02
file: src/phone/standing.rs 23387f9b8815b5a6701a937b895dbebd00dc1e3165ad7cc73c69e965e9465c05
file: src/phone/turns.rs bae837a8f12ce637ecbcd7e2c57f8b64e1a659624f1a6119a3926b52c2922a49
file: src/terminal.rs e6f2374b4885896179c52786736604dc449be9f5af101bbba4250259d8834607
file: tests/whole/remote.rs db468b58b94980552aa359287aa80bd1d3f0469b55c1446c48e93959453ea8e6
file: tests/whole/support/world.rs b20ed9f77b43a118c2fc24ca69574dc1de0465375f51f96860ca8e250bc28bfc
file: tools/phone/drive.mjs 656b7a738edf8fc217e25960a1bc970fe0e7f5d478981d4ebd7f16c5c18d3306
file: tools/phone/run.sh 0e4c93c873cecd47df5042b1da481e034650f79c69aa7a73f460d56cc07d59e0

- [ok] one-job-per-file: src/phone/standing.rs:1 the new file tells whether a question stands on a screen; ask.rs reads one, phone.rs of the desk says how a terminal stands for a phone, remote.rs does what a phone wants, and means.js says what spoken words mean
- [ok] decisions-are-pure: src/phone/standing.rs:37 the looks, the quiet after an answer and what counts as the same question are functions of a question and a given moment; choiceOf in means.js gets words and choices alone; both are called by tests with plain values
- [not here] every-effect-behind-a-seam: no database and no network in the change; the shell is reached by send and scroll of its trait, as before, and the tests read both
- [ok] dependencies-point-one-way: src/terminal.rs:15 the terminal and the desk use phone::standing and phone::ask, and those use neither
- [ok] names-say-what-it-is: src/phone/standing.rs:11 Standing, look, asks, answered; has_own_mark in ask.rs; asked_on and stance in the desk; whichOne and showOnly in the page
- [ok] types-say-what-it-is: src/phone/standing.rs:29 how the looks went is an enum; no function is called with a bare bool
- [ok] no-second-copy: src/desk/phone.rs:181 whether a screen asks is written once, in asked_on, and the cards and the guard of a line both use it
- [ok] written-once: src/desk/remote.rs:24 the three checks are a constant beside its one use; the number of the app stands in docs/phone/install.js alone, and its test writes it out as the expected value
- [ok] units-in-the-name: src/desk/remote.rs:197 times are Instant and Duration, and lines holds rows, as its comment says
- [not here] errors-are-typed: nothing of the change can fail with an error; what is not typed is told as Said
- [ok] nothing-is-dropped-in-silence: src/desk/remote.rs:50 a line or a Return that a question keeps back is told to the phone, which has the words again; a question with more than nine choices is none, as before
- [ok] secrets-stay-out-of-the-code: src/desk/remote.rs:138 what was typed stays in Told and no line of the log was added
- [ok] use-what-the-workspace-holds: src/phone/ask.rs:100 only std and serde, and the cut and the frames of plain.rs
- [not here] public-names-only: there is one crate
- [ok] borrow-before-clone: src/desk/phone.rs:190 the question is cloned once for a card that has one; reading a screen makes its rows as text once for each look, half a second apart
- [ok] a-log-answers-what-happened: src/desk/remote.rs:121 the change adds no unit of work of its own; what a phone is told of a line that did not go is its answer
- [not here] a-failure-log-says-what-next: the change adds no warn and no error
- [not here] logs-hold-no-content: the change adds no line to the log
- [breach] a-test-for-every-behaviour: tests/whole/remote.rs:247 items 1, 2, 9 and 10 have their tests there, 3 to 8 in the parts means and question of drive.mjs; the Mac and the app were not tried together, since the one end is tested with a made-up phone and the other with a made-up Mac, and one test holds the message between them to its letters
- [ok] a-test-can-fail: src/phone/standing.rs:147 expected values are written out; the two tests of a scrolled view and of two terminals in the page were seen to fail before they were right; it was not shown for each test
- [ok] the-failures-are-tested: tests/whole/remote.rs:301 an answer that does not work, a line at a question, a question that comes before the Return, a screen newer than the card, a number that no choice has
- [ok] tests-touch-nothing-real: tests/whole/remote.rs:247 stand-ins for the shell and the phone; drive.mjs serves its page on a free port of this computer, as before
- [ok] tests-clean-up-after-themselves: tools/phone/drive.mjs:1 nothing new is made; the two parts end as the others do
- [breach] no-test-is-weakened: tests/whole/remote.rs:204 one assertion said that a list is no question once the agent has told that it works; by item 1 of the spec it stands until it is gone from the screen, so it now says that, and that it is gone after
- [ok] say-what-was-tested-and-what-was-not: reviews/45_answer_an_agent.md:1 the pull request says it in its part Tested
- [ok] done-is-proved: tools/phone/run.sh:8 after the last change: cargo test, clippy, fmt, the tests and lint of the app and all parts of the page, each ended with 0
- [ok] nothing-left-behind-in-the-code: android/app/src/main/assets/means.js:1 the diff was read through, and holds the change alone
- [ok] nothing-left-behind-on-the-machine: tools/phone/run.sh:8 pictures in target/phone and a built app in android/app/build, both ignored by git
- [ok] the-diff-is-only-the-task: specs/45_answer_an_agent.xml:33 every changed path is named there; src/phone/devices.rs is named and needed no change
- [ok] no-code-before-an-approved-spec: specs/45_answer_an_agent.xml:1 ordered by the operator on 2027-01-02 and committed before the code; item 5 was made more exact and committed before the code of the page
- [ok] a-spec-leaves-no-choice-open: android/app/src/main/assets/means.js:56 one thing was decided while building, that "to" or "for" alone shows the second or the fourth choice and does not take it, and the pull request says so
