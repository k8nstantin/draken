// The page of the app: what the app says of itself and of the Mac goes from here to the part it is for. The page knows
// the Bridge alone, and all text is put in as text.
import {$, S, app, byId, forget, isAway, now} from './base.js';
import * as disc from './disc.js';
import {all, begin as beginDrum, empty, fly, hear as hearDrum, measure, settled, turnedOver} from './drum.js';
import * as drumTalk from './drumtalk.js';
import * as screen from './screen.js';
import * as sending from './sending.js';
import * as talk from './talk.js';
import {around, folds, follow, go, leave, resized, setLetters, tellAgain} from './terminal.js';

const main = document.querySelector('main'), before = $('before');

// ---- what comes before the drum ----

const BEFORE = {
  ask: ['', '', 'Connect', 'Not now'],
  seek: ['Looking for your Mac', ''],
  scan: ['Scan the code on your Mac', 'There: right click, Control remotely'],
  finger: ['Your finger, please', ''],
  locked: ['Your finger, please', '', 'Give my finger'],
  lost: ['Your Mac is not found on this Wi-Fi', 'Draken has to run, with wireless on', 'Try again', 'Scan again'],
  used: ['This code is not good any more', 'Click the card on your Mac for a new one', '', 'Scan again'],
  strange: ['Your Mac does not know this phone', 'There: right click, Control remotely. Then scan the code.', '', 'Scan again'],
  old: ['Install the app again', 'It is of another age than Draken on your Mac'],
  no_finger: ['Set up a fingerprint in the settings of your phone first', '', 'Try again'],
  no_camera: ['Allow the camera in the settings of your phone', '', '', 'Scan again']
};

function stand({stage, mac, replaces}) {
  const isIn = stage === 'in' || stage === 'away', was = S.stage;
  S.stage = stage;
  document.body.classList.toggle('scan', stage === 'scan');
  main.classList.toggle('gone', isAway());
  before.hidden = isIn; $('home').hidden = !isIn;
  if (isIn) return stays(was);
  // Nothing of a terminal stays while the finger is awaited.
  $('drum').hidden = true; $('terminal').hidden = true; nothing();
  const [says, more, again, scans] = BEFORE[stage], isAsk = stage === 'ask';
  before.querySelector('h1').textContent = isAsk ? `Connect to ${mac}?` : says;
  before.querySelector('p').textContent = !isAsk ? more : replaces ? 'It takes the place of the Mac you have now' : 'Only if this is your Mac';
  $('again').hidden = !again; $('again').textContent = again || ''; $('scan').hidden = !scans; $('scan').textContent = scans || '';
}

function nothing() {
  leave(); drumTalk.hushDrum(); empty(); screen.forget(new Set());
  for (const kept of [S.over, S.words, S.sent]) kept.clear();
}

// On the drum or in a terminal: there it stays, whatever comes of the connection.
function stays(was) {
  $('terminal').hidden = false;
  if ($('drum').hidden && isAway()) { $('drum').hidden = false; measure(); }
  if (!isAway() && was !== 'in') tellAgain();
  if (!$('drum').hidden) changed();
  talk.redrawLine();
}
$('again').onclick = () => app.say(S.stage === 'ask' ? 'connect' : 'again');
$('scan').onclick = () => app.say(S.stage === 'ask' ? 'leave' : 'scan');

// ---- what the Mac says ----

function changed(id) {
  if ($('drum').hidden) return;
  all();
  if (S.open !== null) { around(); if (id === now()?.id) talk.changeWords(id); talk.redrawLine(); }
}

let coming = null; // a terminal that was made for this phone, whose card is still on its way
function drum(news) {
  // Draken was started anew: its numbers stand for other terminals now, and nothing said to the old ones is for them.
  if (news.now_ms < S.runs) nothing();
  const was = now()?.id, told = hearDrum(news);
  forget(); screen.forget(new Set(S.clusters.flatMap(c => c.parts).map(p => p.id)));
  if ($('drum').hidden) { $('drum').hidden = false; measure(); return fly(); }
  settled(told);
  if (S.open !== null) follow(was);
  arrives();
}
function arrives() { if (coming !== null && byId(coming)) { const id = coming; coming = null; go(id); } }

function said(what) {
  if (what.new !== undefined) { coming = what.new; arrives(); }
  else if (what.not_new !== undefined) tells(what.not_new);
  else sending.came(what);
}
const tells = text => { if (S.open !== null) talk.note(text); else drumTalk.dNote(text, 3500); };

function newTerminal() { if (isAway()) return tells('Your Mac is away'); sending.settle(); app.tell({new: screen.size(1)}); }

window.hear = json => {
  const {stage, drum: news, screen: rows, said: what, unsent, heard, deaf, hears, letters, back, keyboard} = JSON.parse(json);
  if (hears !== undefined) main.classList.toggle('mute', !hears);
  if (letters !== undefined) setLetters(letters);
  if (stage) stand(JSON.parse(json));
  if (news) drum(news);
  if (rows) { screen.hear(rows); if (rows.id === now()?.id) folds(); }
  if (what) said(what);
  if (unsent) sending.stayed(unsent);
  if (heard) { talk.heard(heard); drumTalk.heard(heard); }
  if (deaf) { talk.deaf(deaf); drumTalk.deaf(deaf); }
  if (back) leave();
  if (keyboard === false) { talk.leaveField(); orient(); }
};

// A screen whose shorter side has so many px is a tablet: spec 41, item 64.
const TABLET = 600;
// Turned over, or with a keyboard: while words are typed the way it is held does not count.
function orient() {
  if (document.activeElement === $('say')) return;
  main.classList.toggle('tablet', Math.min(innerWidth, innerHeight) >= TABLET);
  const isWide = innerWidth > innerHeight;
  if (isWide === S.isWide) return;
  S.isWide = isWide; main.classList.toggle('wide', isWide); disc.closeKeys(); setLetters(S.letters); turnedOver();
}

sending.begin({changed, says: tells});
drumTalk.begin(newTerminal); beginDrum(newTerminal, drumTalk.dFace);
stand({stage: 'seek'});
new ResizeObserver(() => {
  orient(); if ($('drum').hidden) return;
  if (S.open === null || S.isWide) measure();
  if (S.open !== null) { screen.bottom(); resized(); }
}).observe(main);
setInterval(() => { if (forget()) changed(); }, 500);
// Out of sight what waits to be taken back goes to the Mac; the app sees to that, and the page forgets it.
document.addEventListener('visibilitychange', () => { if (document.hidden) { sending.settle(); talk.endHearing(); drumTalk.hushDrum(); changed(); } });
app.say('ready');
