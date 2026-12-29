// The drum of docs/phone.html, with what the Mac says in the place of what was made up there. The page knows the Bridge
// alone: it says single words to it, and hears plain values. All text is put in as text.
'use strict';
{
const $ = id => document.getElementById(id);
const ANGLE = 34, SHARE = .445, LEAST = 306, EYE = 2.5, MIN = 60000;
const still = matchMedia('(prefers-reduced-motion:reduce)').matches;
const phone = word => window.Phone?.say(word);

// One split speaks for its terminal: the first one in this order, and of two that ask the one that waits longer.
const RANK = {asks: 0, failed: 1, working: 2, ended: 3, done: 4, quiet: 5};
// Green works, yellow needs the operator, red has stopped. Grey is a shell that waits for a command.
const TINT = {asks: 'yellow', failed: 'red', working: 'green', ended: 'red', done: 'red', quiet: 'grey'};
const LINE = {yellow: 0, red: 1, green: 2, grey: 3};
const SAYS = {asks: 'Needs you', failed: 'Failed', working: 'Working', ended: 'Ended', done: 'Done', quiet: 'Quiet'};
const DRAKEN = 0, FLIES = 1250, SMALL = .03, PLACES = 6; // the flight and the places as on the Mac

let clusters = [], phrase = '', began = 0; // began: when Draken began, by the clock of this phone
let ring = [], pos = 0, goal = null, speed = 0;
let held = null, touched = 0, waitsToSort = false, high = 300, step = 280, drawing = 0;
let flight = null, turns = 0, seen = 'seek';
const cards = new Map();

const byId = id => clusters.find(c => c.id === id);
const best = c => [...c.parts].sort((a, b) => RANK[a.state] - RANK[b.state] || a.since_ms - b.since_ms)[0];
const asks = id => id > 0 && best(byId(id)).state === 'asks';
const asking = () => clusters.filter(c => asks(c.id)).sort((a, b) => best(a).since_ms - best(b).since_ms);
const ago = p => { const m = Math.floor((Date.now() - began - p.since_ms) / MIN); return m < 1 ? 'just now' : m < 60 ? m + ' min' : Math.floor(m / 60) + ' h ' + m % 60 + ' min'; };
const mod = (a, n) => ((a % n) + n) % n;
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
const dot = p => el('i', 'dot ' + TINT[p.state]);
const front = () => ring[mod(Math.round(pos), ring.length)];

// ---- the drum ----

function order() {
  const by = (a, b) => { const x = best(a), y = best(b);
    return LINE[TINT[x.state]] - LINE[TINT[y.state]] || (x.state === 'asks' ? x.since_ms - y.since_ms : y.since_ms - x.since_ms); };
  const empty = Math.max(1, PLACES - clusters.length);
  return [DRAKEN, ...[...clusters].sort(by).map(c => c.id), ...Array.from({length: empty}, (_, i) => -1 - i)];
}

function sort(keep) {
  ring = order();
  pos = Math.max(0, ring.indexOf(keep));
  goal = null; swing = 0; waitsToSort = false;
}

function turnTo(index) {
  const n = ring.length, away = mod(index - pos + n / 2, n) - n / 2;
  goal = Math.round(pos + away); turns++;
  if (still) { pos = goal; goal = null; }
  draw();
}

function fill(c) {
  let card = cards.get(c.id);
  if (!card) { card = el('div', 'card'); card.dataset.id = c.id; card.setAttribute('role', 'option'); cards.set(c.id, card); $('turning').append(card); }
  const p = best(c), calls = p.state === 'asks', head = el('header'), title = el('div'), state = el('span', 'state ' + TINT[p.state]);
  card.dataset.tint = TINT[p.state];
  state.append(dot(p), (calls && p.name !== c.name ? p.name + ' needs you' : SAYS[p.state]) + (calls ? ', ' + ago(p) : ''));
  title.append(el('b', '', c.name), state); head.append(title);
  const last = el('div', 'last'), inside = [head, el('p', 'ask', c.said), last];
  last.append(...c.last.map(line => el('p', 'l', line)));
  // The splits by name, each with the dot of its state.
  if (c.parts.length > 1) {
    const tabs = el('div', 'tabs');
    tabs.append(...c.parts.map(o => { const one = el('span'); one.append(dot(o), o.name); return one; }));
    inside.push(tabs);
  }
  inside.push(el('div', 'shade'));
  card.replaceChildren(...inside);
}

function callLine() {
  const n = asking().length, b = $('calls');
  b.classList.toggle('calls', n > 0 && seen !== 'away');
  b.textContent = seen === 'away' ? 'Your Mac is away' : n > 1 ? n + ' are looking for you' : n ? asking()[0].name + ' is looking for you' : 'Nobody is looking for you';
}

// ---- the Draken screen ----

const HALF = ['.....####', '...######', '..#######', '.########', '.########', '.########', '..#######', '...######', '.#.#.##.#', '#..#.#..#', '#.#..#.#.', '.#.#..#.#', '.#..#.#..', '..#..#..#'];
const EYES = [[3, 4], [6, 2], [6, 5], [10, 2], [10, 5], [13, 4]];
const inBody = (x, y) => HALF[y]?.[x < 9 ? x : 17 - x] === '#';
function own() {
  const d = el('div', 'card draken'), octopus = el('canvas');
  octopus.width = 220; octopus.height = 180; octopus.id = 'octopus';
  d.append(octopus, el('h1', '', 'Draken'), el('p', 'own', 'AI 大师 · 孙子 Sun Tzu'), el('p', 'phrase'), el('p', 'report'), el('div', 'tallies'), el('div', 'shade'));
  d.dataset.id = DRAKEN; cards.set(DRAKEN, d); $('turning').append(d);
  for (let id = -1; id >= -PLACES; id--) {
    const o = el('div', 'card outline'); o.dataset.id = id;
    o.append(el('span', '', 'Empty place'), el('div', 'shade')); cards.set(id, o); $('turning').append(o);
  }
}

function words() {
  const d = cards.get(DRAKEN), many = (n, word) => n + ' ' + word + (n === 1 ? '' : 's');
  const all = clusters.flatMap(c => c.parts), virtual = all.filter(p => p.virtual).length;
  d.querySelector('.phrase').textContent = phrase && '\u201c' + phrase + '\u201d';
  d.querySelector('.report').textContent = many(clusters.length, 'terminal') + ' \u00b7 ' + many(all.length - clusters.length, 'split') + ' \u00b7 ' + virtual + ' virtual';
  d.querySelector('.tallies').replaceChildren(...[['yellow', 'need you'], ['green', 'working'], ['red', 'stopped']].map(([tint, says]) => {
    const n = all.filter(p => TINT[p.state] === tint).length, t = el('div', 'tally ' + tint), b = el('b');
    t.dataset.tint = tint; b.append(el('i', 'dot'), n); t.append(b, n === 1 && tint === 'yellow' ? 'needs you' : says); return t; }));
}

// The octopus as the Mac draws it: 18 by 14 pixels, waving arms, red lamps for eyes.
const rgb = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
const toward = (hex, to, share) => 'rgb(' + rgb(hex).map(v => Math.round(v + (to - v) * share)).join() + ')';
function paint(canvas, colour, mood) {
  const g = canvas.getContext('2d'), t = still ? 0 : performance.now(), wave = (at, ms) => Math.sin(at / ms), of = 10;
  const hop = {asks: -Math.max(0, wave(t, 170)) * 1.8, quiet: wave(t, 700) * .4}[mood] || 0;
  const box = (x, y, w, h) => g.fillRect(Math.round((x + 1.5) * of), Math.round((y + 3 + hop) * of), Math.round(w * of), Math.round(h * of));
  g.clearRect(0, 0, 220, 180);
  const arms = mood === 'works' ? 80 : 320, lamps = mood === 'works' ? 70 : 260;
  const light = toward(colour, 255, .5), dark = toward(colour, 0, .42);
  for (let y = 0; y < 14; y++) for (let x = 0; x < 18; x++) {
    if (!inBody(x, y)) continue;
    g.fillStyle = !inBody(x, y - 1) ? light : !inBody(x, y + 1) || (y > 1 && x > 9 && !inBody(x + 1, y)) ? dark : colour;
    box(x + (y > 7 ? Math.round(wave(t + (y * .8 + x) * arms, arms)) : 0), y, 1.04, 1.04);
  }
  const shut = mood === 'quiet' || mood === 'stopped' || (mood !== 'works' && t % 3600 < 130);
  EYES.forEach(([x, y], i) => {
    g.fillStyle = toward(colour, 0, .92); box(x - .3, y - .3, 2.6, 2.6);
    g.globalAlpha = shut ? .2 : .65 + .35 * wave(t + i * lamps * 1.3, lamps);
    g.fillStyle = '#ff5146'; box(x, y, 2, 2); g.globalAlpha = 1;
  });
}
function octopus() {
  if (document.hidden) return;
  if (!$('drum').hidden) { if (flight || front() === DRAKEN) paint($('octopus'), '#4fd8ff', flight ? 'works' : 'done'); }
  else if (seen !== 'scan') paint($('waiting'), '#4fd8ff', seen === 'seek' ? 'works' : 'done');
}
if (!still) setInterval(octopus, 60);

// It begins far away and small, in a corner or in the middle, and spins until the Draken screen is in front.
function fly() {
  sort(DRAKEN); all(); octopus();
  if (still) return;
  const w = $('stage').clientWidth / 2, h = $('stage').clientHeight / 2;
  flight = {since: null, from: [[-w, -h], [w, -h], [-w, h], [w, h], [0, 0]][Math.floor(Math.random() * 5)], spins: Math.max(PLACES, ring.length)};
  pos = -flight.spins; draw();
}
function flown(now) {
  flight.since ??= now;
  const left = (1 - Math.min(1, (now - flight.since) / FLIES)) ** 3;
  pos = -flight.spins * left;
  $('turning').style.transform = `translate(${flight.from[0] * left}px,${flight.from[1] * left}px) scale(${1 - (1 - SMALL) * left})`;
  if (left) draw(); else land();
}
function land() { flight = null; pos = 0; $('turning').style.transform = ''; }

function place() {
  const n = ring.length, r = high / 2 / Math.tan(ANGLE / 2 * Math.PI / 180) * 1.03;
  for (const [id, card] of cards) if (!ring.includes(id)) card.style.visibility = 'hidden';
  ring.forEach((id, i) => {
    const card = cards.get(id), away = mod(i - pos + n / 2, n) - n / 2, far = Math.abs(away);
    card.style.visibility = far > 2.4 ? 'hidden' : '';
    card.style.height = high + 'px'; card.style.marginTop = -high / 2 + 'px';
    card.style.transform = `perspective(${EYE * high}px) translateZ(${-r}px) rotateX(${-ANGLE * away}deg) translateZ(${r}px)`;
    card.style.zIndex = 100 - Math.round(far * 10);
    card.classList.toggle('front', far < .5);
    card.setAttribute('aria-selected', far < .5);
    card.lastChild.style.opacity = Math.min(.7, .2 * far);
  });
  const at = mod(Math.round(pos), n);
  if (at !== ticked) {
    ticked = at;
    if (!flight && (held || goal !== null)) buzz(ring[at] > 0 && best(byId(ring[at])).state === 'asks' ? 14 : 6);
  }
}

function draw() { if (!drawing) drawing = requestAnimationFrame(turn); }
let before = 0, swing = 0, ticked = 0;
// Before the first tap the page may not: it would only be told so.
const buzz = how => { if (navigator.userActivation?.hasBeenActive ?? true) navigator.vibrate?.(how); };
function turn(now) {
  drawing = 0;
  const passed = Math.min(40, now - before || 16); before = now;
  if (flight) flown(now);
  if (goal !== null && !held) {
    for (let i = 0; i < 4; i++) { const dt = passed / 4000; swing += ((goal - pos) * 190 - swing * 27) * dt; pos += swing * dt; }
    if (Math.abs(goal - pos) < .002 && Math.abs(swing) < .02) { pos = mod(goal, ring.length); goal = null; swing = 0; } else draw();
  }
  place();
}

function measure() {
  high = Math.max(LEAST, Math.round($('stage').clientHeight * SHARE)); step = high * .75;
  place();
}

function all() { clusters.forEach(fill); callLine(); words(); place(); }

// What is new comes to its place only while no thumb is on the drum.
function comeForward() {
  if (!waitsToSort || flight || held || goal !== null || Date.now() - touched < 1300) return;
  const here = front(), wasAsking = asks(here), calls = ring.filter(asks).length;
  const isNew = waitsToSort === 'asks';
  sort(here); all();
  if (isNew && !wasAsking && calls) turnTo(1);
}

const stage = $('stage');
stage.addEventListener('pointerdown', e => {
  if (held || e.button) return;
  stage.setPointerCapture(e.pointerId);
  const flew = !!flight; if (flew) { land(); draw(); }
  held = {id: e.pointerId, y: e.clientY, x: e.clientX, from: pos, moved: false, turning: flew || goal !== null, trail: [[e.timeStamp, e.clientY]]};
  goal = null; touched = Date.now();
});
stage.addEventListener('pointermove', e => {
  if (!held || e.pointerId !== held.id) return;
  const by = e.clientY - held.y;
  if (Math.abs(by) > 8) held.moved = true;
  held.trail.push([e.timeStamp, e.clientY]); if (held.trail.length > 6) held.trail.shift();
  if (held.moved) { pos = held.from - by / step; draw(); }
});
const letGo = e => {
  if (!held || e.pointerId !== held.id) return;
  const was = held; held = null; touched = Date.now();
  if (!was.moved && !was.turning && e.type === 'pointerup') {
    const at = document.elementFromPoint(e.clientX, e.clientY), card = at?.closest('.card');
    if (card) take(+card.dataset.id, at);
    return;
  }
  const [t, y] = was.trail[0], late = e.timeStamp - was.trail.at(-1)[0] > 80;
  speed = late ? 0 : (e.clientY - y) / Math.max(1, e.timeStamp - t);
  let to = Math.round(pos - Math.max(-3, Math.min(3, speed * 190 / step)));
  // A short push always turns by one, a quick one and a slow one.
  const pushed = pos - was.from;
  if (to === Math.round(was.from) && (Math.abs(speed) > .25 || Math.abs(pushed) > .15)) to += Math.sign(pushed);
  if (to !== Math.round(was.from)) turns++;
  swing = late ? 0 : -Math.max(-3, Math.min(3, speed)) * 1000 / step;
  goal = to; if (still) { pos = goal; goal = null; }
  draw();
};
// The terminals open in the next piece: until then a tap brings a card to the front.
function take(id, at) {
  const tally = at.closest('.tally');
  if (tally && id === front()) {
    const own = ring.findIndex(c => c > 0 && TINT[best(byId(c)).state] === tally.dataset.tint);
    const i = own > 0 ? own : ring.findIndex(c => c > 0 && byId(c).parts.some(p => TINT[p.state] === tally.dataset.tint));
    if (i > 0) turnTo(i);
  } else if (id !== front()) turnTo(ring.indexOf(id));
}
stage.addEventListener('pointerup', letGo);
stage.addEventListener('pointercancel', letGo);
$('calls').onclick = () => { const a = asking()[0]; if (a && seen === 'in') { sort(front()); all(); turnTo(ring.indexOf(a.id)); } };

// ---- what the app says ----

const BEFORE = {
  ask: ['', '', 'Connect', 'Not now'],
  seek: ['Looking for your Mac', ''],
  scan: ['Scan the code on your Mac', 'There: right click, Go wireless'],
  finger: ['Your finger, please', ''],
  locked: ['Your finger, please', '', 'Give my finger'],
  lost: ['Your Mac is not found on this Wi-Fi', 'Draken has to run, with wireless on', 'Try again', 'Scan again'],
  used: ['This code is not good any more', 'Click the card on your Mac for a new one', '', 'Scan again'],
  strange: ['Your Mac does not know this phone', 'There: right click, Go wireless, Remove this phone. Then Go wireless again.', '', 'Scan again'],
  old: ['Install the app again', 'It is of another age than Draken on your Mac'],
  no_finger: ['Set up a fingerprint in the settings of your phone first', '', 'Try again'],
  no_camera: ['Allow the camera in the settings of your phone', '', '', 'Scan again']
};

function stand(next, mac, replaces) {
  const showsDrum = next === 'in' || next === 'away';
  seen = next;
  document.body.classList.toggle('scan', next === 'scan');
  $('before').hidden = showsDrum;
  if (showsDrum) { callLine(); if (!$('drum').hidden) return; if (next === 'away') { $('drum').hidden = false; measure(); } return; }
  // Nothing of a terminal stays while the finger is awaited.
  $('drum').hidden = true; held = null; flight = null; goal = null;
  for (const c of clusters) { cards.get(c.id)?.remove(); cards.delete(c.id); }
  clusters = []; sort(DRAKEN);
  const [says, more, again, scans] = BEFORE[next];
  $('before').querySelector('h1').textContent = says; $('before').querySelector('p').textContent = more;
  $('again').hidden = !again; $('again').textContent = again || ''; $('scan').hidden = !scans; $('scan').textContent = scans || '';
  if (next === 'ask') { $('before').querySelector('h1').textContent = `Connect to ${mac}?`; $('before').querySelector('p').textContent = replaces ? 'It takes the place of the Mac you have now' : 'Only if this is your Mac'; }
  if (still) octopus();
}
$('again').onclick = () => phone(seen === 'ask' ? 'connect' : 'again');
$('scan').onclick = () => phone(seen === 'ask' ? 'leave' : 'scan');

function drum(news) {
  const before = new Set(clusters.filter(c => asks(c.id)).map(c => c.id));
  const known = new Map(clusters.map(c => [c.id, c]));
  for (const c of news.cards) known.set(c.id, c);
  for (const [id, card] of cards) if (id > 0 && !news.all.includes(id)) { card.remove(); cards.delete(id); }
  const gone = front() > 0 && !news.all.includes(front());
  clusters = news.all.map(id => known.get(id)).filter(c => c?.parts.length);
  began = Date.now() - news.now_ms; phrase = news.phrase;
  if ($('drum').hidden) { $('drum').hidden = false; measure(); return fly(); }
  if (gone || clusters.some(c => !ring.includes(c.id)) || ring.some(id => id > 0 && !byId(id))) { const turned = goal !== null; sort(gone ? DRAKEN : front()); if (turned) draw(); }
  if (clusters.some(c => asks(c.id) && !before.has(c.id))) waitsToSort = 'asks';
  else if (!waitsToSort && order().join() !== ring.join()) waitsToSort = true;
  all();
}

window.hear = json => { const says = JSON.parse(json); if (says.stage) stand(says.stage, says.mac, says.replaces); if (says.drum) drum(says.drum); };

own(); sort(DRAKEN); words(); stand('seek');
new ResizeObserver(() => { if (!$('drum').hidden) measure(); }).observe(document.querySelector('main'));
setInterval(comeForward, 250);
// The minutes on the cards go on.
setInterval(() => { if (!$('drum').hidden && !document.hidden && !held && goal === null && !flight) all(); }, 20000);
phone('ready');
}
