// The drum: its cards, how they turn under a thumb, and what a touch on one of them does.
import {$, DRAKEN, S, SAYS, ago, asking, asks, best, buzz, byId, dot, drawn, el, isAway, mod, since, state, still, tint} from './base.js';
import {own, paint, words} from './draken.js';
import {choose, line, takeBack, undo} from './sending.js';
import {enter, leave} from './terminal.js';

const ANGLE = 34, SHARE = .445, LEAST = 306, EYE = 2.5;
const FLIES = 1250, SMALL = .03, PLACES = 6; // the flight and the places as on the Mac
const LINE = {yellow: 0, red: 1, green: 2, grey: 3};

let ring = [], pos = 0, goal = null, swing = 0, before = 0, ticked = 0, drawing = 0;
let held = null, touched = 0, waitsToSort = false, high = 300, step = 280, flight = null, bright = null;
let makes = () => {}, faces = () => {};
const cards = new Map(), answered = new Set(), stage = $('stage'), main = document.querySelector('main');
const at = p => ring[mod(Math.round(p), ring.length)];
const front = () => at(pos);
// The terminal in front, or the one that the drum turns to; none is Draken's own screen or an empty place.
export const inFront = () => { const id = at(goal ?? pos); return id > 0 ? id : null; };

function order() {
  const by = (a, b) => { const x = best(a), y = best(b);
    return LINE[tint(x)] - LINE[tint(y)] || (state(x) === 'asks' ? since(x) - since(y) : since(y) - since(x)); };
  const empty = Math.max(1, PLACES - S.clusters.length);
  return [DRAKEN, ...[...S.clusters].sort(by).map(c => c.id), ...Array.from({length: empty}, (_, i) => -1 - i)];
}

function sort(keep) {
  ring = order(); pos = Math.max(0, ring.indexOf(keep));
  goal = null; swing = 0; waitsToSort = false;
}

function turnTo(index) {
  const n = ring.length, away = mod(index - pos + n / 2, n) - n / 2;
  goal = Math.round(pos + away);
  if (still) { pos = goal; goal = null; rests(); }
  draw();
}
export const turnToId = id => { const i = ring.indexOf(id); if (i >= 0) turnTo(i); };
function turnToTint(colour) {
  const own = ring.findIndex(c => c > 0 && tint(best(byId(c))) === colour);
  const i = own > 0 ? own : ring.findIndex(c => c > 0 && byId(c).parts.some(p => tint(p) === colour));
  if (i > 0) turnTo(i);
}

// The splits by name, each with the dot of its state.
const tabs = c => { const t = el('div', 'tabs'); t.append(...c.parts.map(p => { const one = el('span'); one.append(dot(p), p.name); return one; })); return t; };

function fill(c) {
  if (answered.has(c.id)) return;
  let card = cards.get(c.id);
  if (!card) { card = el('div', 'card'); card.dataset.id = c.id; card.setAttribute('role', 'option'); cards.set(c.id, card); $('turning').append(card); }
  const p = best(c), calls = state(p) === 'asks', head = el('header'), title = el('div'), stands = el('span', 'state ' + tint(p));
  stands.append(dot(p), calls && p.name !== c.name ? p.name + ' needs you' : SAYS[state(p)]);
  if (calls) stands.append(el('span', '', ', ' + ago(p)));
  title.append(el('b', '', c.name), stands); head.append(title);
  const last = el('div', 'last'), inside = [head, el('p', 'ask', drawn(c.said)), last], choices = calls && p.ask?.choices || [];
  last.append(...c.last.slice(calls ? -5 : -8).map(text => el('p', 'l', drawn(text))));
  if (c.parts.length > 1 && !calls) inside.push(tabs(c));
  // With more than three the whole question is answered in the open terminal.
  if (choices.length && choices.length <= 3) {
    const picks = el('div', 'picks');
    choices.forEach((text, n) => { const b = el('div', 'pick', text); b.dataset.n = n; picks.append(b); });
    inside.push(picks);
  }
  card.replaceChildren(...inside, el('div', 'shade'));
  last.style.visibility = calls && last.clientHeight < 44 ? 'hidden' : ''; // less than two lines tell nothing
}

function callLine() {
  const n = asking().length, b = $('calls');
  b.classList.toggle('calls', n > 0 && !isAway());
  b.textContent = isAway() ? 'Mac away' : n > 1 ? n + ' need you' : n ? '1 needs you' : 'All quiet';
}

export function all() { S.clusters.forEach(fill); callLine(); words(); faces(); place(); }

// It begins far away and small, in a corner or in the middle, and spins until the Draken screen is in front.
export function fly() {
  sort(DRAKEN); all(); octopus();
  if (still) return;
  const w = stage.clientWidth / 2, h = stage.clientHeight / 2;
  flight = {since: null, from: [[-w, -h], [w, -h], [-w, h], [w, h], [0, 0]][Math.floor(Math.random() * 5)], spins: Math.max(PLACES, ring.length)};
  pos = -flight.spins; draw();
}
function flown(time) {
  flight.since ??= time;
  const left = (1 - Math.min(1, (time - flight.since) / FLIES)) ** 3;
  pos = -flight.spins * left;
  $('turning').style.transform = `translate(${flight.from[0] * left}px,${flight.from[1] * left}px) scale(${1 - (1 - SMALL) * left})`;
  if (left) draw(); else land();
}
function land() { flight = null; pos = 0; $('turning').style.transform = ''; rests(); }

function place() {
  const n = ring.length, r = high / 2 / Math.tan(ANGLE / 2 * Math.PI / 180) * 1.03;
  for (const [id, card] of cards) if (!ring.includes(id)) card.style.visibility = 'hidden';
  ring.forEach((id, i) => {
    const card = cards.get(id), away = mod(i - pos + n / 2, n) - n / 2, far = Math.abs(away), look = card.style;
    look.visibility = far > 2.4 ? 'hidden' : '';
    look.height = high + 'px'; look.marginTop = -high / 2 + 'px';
    look.transform = `perspective(${EYE * high}px) translateZ(${-r}px) rotateX(${-ANGLE * away}deg) translateZ(${r}px)`;
    look.zIndex = 100 - Math.round(far * 10);
    card.classList.toggle('front', far < .5);
    card.setAttribute('aria-selected', far < .5);
    card.lastChild.style.opacity = Math.min(.7, .2 * far);
    look.setProperty('--sheen', Math.min(1, far * 2)); look.setProperty('--light', (27 - away * 60) + '%');
  });
  const is = mod(Math.round(pos), n);
  if (is === ticked) return;
  ticked = is;
  if (!flight && (S.open === null || S.isWide) && (held || goal !== null)) buzz(asks(ring[is]) ? 14 : 6);
}

function draw() { if (!drawing) drawing = requestAnimationFrame(turn); }
function turn(time) {
  drawing = 0;
  const passed = Math.min(40, time - before || 16); before = time;
  if (flight) flown(time);
  if (goal !== null && !held) {
    // A quick push runs out softly over several cards, a short one goes to its card at once.
    for (let i = 0; i < 4; i++) { const dt = passed / 4000, long = Math.abs(goal - pos) > 1.2; swing += ((goal - pos) * (long ? 60 : 190) - swing * (long ? 14 : 27)) * dt; pos += swing * dt; }
    if (Math.abs(goal - pos) < .002 && Math.abs(swing) < .02) { pos = mod(goal, ring.length); goal = null; swing = 0; rests(); } else draw();
  }
  place();
}

export function measure() {
  high = S.isWide ? Math.round(stage.clientHeight * .4) : Math.max(LEAST, Math.round(stage.clientHeight * SHARE));
  $('terminal').style.setProperty('--cut', (stage.clientHeight - high) / 2 + 'px'); step = high * .75;
  place();
}

// In landscape the terminal beside the wheel is the one in front, once the wheel has come to rest.
function rests() {
  if (!S.isWide || flight || held || goal !== null) return;
  const id = front();
  if (id > 0) { if (id !== S.open) enter(id); } else if (S.open !== null) leave();
}

// What is new comes to its place only while no thumb is on the drum.
function comeForward() {
  if (!waitsToSort || flight || held || goal !== null || (S.open !== null && !S.isWide) || Date.now() - touched < 1300) return;
  const here = front(), wasAsking = asks(here), isNew = waitsToSort === 'asks';
  sort(here); all();
  if (isNew && !wasAsking && !S.isWide && asking().length) turnTo(1);
}

// Turned over: what was seen stays seen.
export function turnedOver() {
  if (flight) land();
  goal = null; swing = 0;
  if (S.open !== null) { sort(S.open); $('drum').inert = !S.isWide; }
  measure(); all(); rests();
}

function lit(card) { bright?.classList.remove('touched'); bright = card; card?.classList.add('touched'); }
stage.addEventListener('pointerdown', e => {
  if (held || e.button) return;
  stage.setPointerCapture(e.pointerId);
  const flew = !!flight; if (flew) { land(); draw(); }
  held = {id: e.pointerId, y: e.clientY, from: pos, moved: false, turning: flew || (goal !== null && Math.abs(goal - pos) > .08), trail: [[e.timeStamp, e.clientY]]};
  goal = null; touched = Date.now();
  if (!held.turning) lit(document.elementFromPoint(e.clientX, e.clientY)?.closest('.card'));
});
stage.addEventListener('pointermove', e => {
  if (!held || e.pointerId !== held.id) return;
  const by = e.clientY - held.y;
  if (Math.abs(by) > 14) { held.moved = true; lit(null); }
  held.trail.push([e.timeStamp, e.clientY]); if (held.trail.length > 6) held.trail.shift();
  if (held.moved) { pos = held.from - (by - Math.sign(by) * 14) / step; draw(); }
});
function letGo(e) {
  if (!held || e.pointerId !== held.id) return;
  const was = held; held = null; touched = Date.now(); lit(null);
  if (!was.moved && !was.turning && e.type === 'pointerup') {
    const on = document.elementFromPoint(e.clientX, e.clientY), card = on?.closest('.card');
    if (card) take(+card.dataset.id, on);
    return;
  }
  const [t, y] = was.trail[0], late = e.timeStamp - was.trail.at(-1)[0] > 80;
  const speed = late ? 0 : (e.clientY - y) / Math.max(1, e.timeStamp - t), pushed = pos - was.from;
  let to = Math.round(pos - Math.max(-6, Math.min(6, speed * 230 / step)));
  // A short push always turns by one, a quick one and a slow one.
  if (to === Math.round(was.from) && (Math.abs(speed) > .25 || Math.abs(pushed) > .15)) to += Math.sign(pushed);
  swing = late ? 0 : -Math.max(-3, Math.min(3, speed)) * 1000 / step;
  goal = to; if (still) { pos = goal; goal = null; rests(); }
  draw();
}
stage.addEventListener('pointerup', letGo);
stage.addEventListener('pointercancel', letGo);

// The Draken screen itself is no terminal: only its button makes one. An outline is an empty place for one.
function take(id, on) {
  const isFront = id === front(), pick = on?.closest('.pick'), tally = on?.closest('.tally');
  if (S.isWide) { if (!isFront) turnToId(id); else if (id < 0) makes(); return; }
  if (pick && isFront) return answerHere(id, +pick.dataset.n);
  if (tally && isFront) return turnToTint(tally.dataset.tint);
  if (id > 0) enter(id); else if (id < 0 || on?.id === 'new') makes(); else if (!isFront) turnToId(DRAKEN);
}

// Answered on the drum: the card says so, and the drum goes on to the next one that asks.
export function answerHere(id, n, text) {
  const p = best(byId(id)), wasAsking = state(p) === 'asks', card = cards.get(id);
  if (isAway() || (n !== null && !(wasAsking && p.ask))) return;
  touched = Date.now() + 1200; answered.add(id);
  if (n === null) line(p, text); else choose(p, n);
  const sent = el('div', 'sent'); sent.append(el('small', '', wasAsking ? 'Answered' : 'Sent'), undo()?.what ?? text); card.lastChild.before(sent);
  const later = [setTimeout(() => { answered.delete(id); all(); }, still ? 0 : 1000), setTimeout(() => {
    if (S.open === null && !held && front() === id) turnToId(ring.find(asks) ?? DRAKEN);
  }, still ? 0 : 900)];
  const mine = undo();
  $('undo').onclick = () => {
    if (undo() !== mine) return;
    later.forEach(clearTimeout); answered.delete(id); takeBack(); touched = Date.now(); all(); turnToId(id);
  };
}

$('calls').onclick = () => { const a = asking()[0]; if (a && !isAway()) { sort(front()); all(); turnToId(a.id); } };
$('undo').textContent = 'Undo';
let rolled = 0;
stage.addEventListener('wheel', e => {
  e.preventDefault(); touched = Date.now(); rolled += e.deltaY;
  if (Math.abs(rolled) >= 40) { turnTo((goal ?? Math.round(pos)) + Math.sign(rolled)); rolled = 0; }
}, {passive: false});
stage.addEventListener('keydown', e => {
  const by = {ArrowDown: 1, ArrowUp: -1}[e.key];
  if (by) { e.preventDefault(); touched = Date.now(); turnTo((goal ?? Math.round(pos)) + by); }
  if (e.key === 'Enter') { e.preventDefault(); take(front(), $('new')); }
});

function octopus() {
  if (document.hidden) return;
  if ($('drum').hidden) { if (S.stage !== 'scan') paint($('waiting'), S.stage === 'seek'); } else if (flight || front() === DRAKEN) for (const one of ['octopus', 'large']) paint($(one), !!flight);
}

// What the Mac says of the terminals. While a thumb is on the drum nothing changes its place.
export function hear(news) {
  const before = new Set(S.clusters.filter(c => asks(c.id)).map(c => c.id)), known = new Map(S.clusters.map(c => [c.id, c]));
  for (const c of news.cards) known.set(c.id, c);
  for (const [id, card] of cards) if (id > 0 && !news.all.includes(id)) { card.remove(); cards.delete(id); }
  const here = front(), isGone = here > 0 && !news.all.includes(here);
  S.clusters = news.all.map(id => known.get(id)).filter(c => c?.parts.length);
  S.runs = news.now_ms; S.began = Date.now() - news.now_ms; S.phrase = news.phrase;
  return {before, here, isGone};
}
export function settled({before, here, isGone}) {
  if (isGone || S.clusters.some(c => !ring.includes(c.id)) || ring.some(id => id > 0 && !byId(id))) { const turned = goal !== null; sort(isGone ? DRAKEN : S.isWide && byId(S.open) ? S.open : here); if (turned) draw(); }
  if (S.clusters.some(c => asks(c.id) && !before.has(c.id))) waitsToSort = 'asks';
  else if (!waitsToSort && order().join() !== ring.join()) waitsToSort = true;
  all();
}

// Nothing of a terminal stays on the drum.
export function empty() {
  held = null; flight = null; goal = null; answered.clear();
  for (const c of S.clusters) { cards.get(c.id)?.remove(); cards.delete(c.id); }
  S.clusters = []; sort(DRAKEN);
}

// The open terminal goes back into its card; the next one that asks is the next card then.
export function comesBack(id) {
  if (!byId(id)) sort(DRAKEN);
  else if (S.isWide) { if (front() === id) pos = 0; }
  else { sort(id); if (!asks(id) && asking().length) pos = 1; }
  touched = Date.now(); all();
}

export function begin(newTerminal, face) {
  makes = newTerminal; faces = face;
  const draken = own(newTerminal, turnToTint); cards.set(DRAKEN, draken); $('turning').append(draken);
  for (let id = -1; id >= -PLACES; id--) {
    const o = el('div', 'card outline'); o.dataset.id = id;
    o.append(el('span', '', 'New terminal'), el('div', 'shade')); cards.set(id, o); $('turning').append(o);
  }
  sort(DRAKEN); words();
  if (still) octopus(); else setInterval(octopus, 60);
  setInterval(comeForward, 250);
  // The minutes on the cards go on.
  setInterval(() => { if (!$('drum').hidden && !document.hidden && !held && goal === null && !flight) all(); }, 20000);
  main.addEventListener('contextmenu', e => { if (!e.target.closest('#say')) e.preventDefault(); });
}
