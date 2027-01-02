// The open terminal: what stands above its rows, its splits, and the way in and out.
import {$, S, SAYS, ago, app, asks, best, buzz, byId, dot, el, isAway, now, state, still, tint} from './base.js';
import {drawDeck} from './deck.js';
import {closeKeys} from './disc.js';
import {comesBack, inFront, turnToId} from './drum.js';
import {hushDrum} from './drumtalk.js';
import {bottom, choiceAt, draw, far, lettersChanged, listenTo, newest, onMove, size, staysLow, stopsFinger} from './screen.js';
import {choose, others, settle, undo} from './sending.js';
import {changeWords, endHearing} from './talk.js';
import {isDeaf} from './touch.js';

const pages = $('pages'), look = $('terminal').classList;
let aim = null, settles = 0, told = '', tabs = '';

// The Mac gives it the size of the phone. Told once for each size, and after the finger has come to rest.
let resizes = 0;
function tellOpen() {
  const p = now(); if (!p || isAway()) return;
  const says = {id: p.id, size: size(byId(S.open).parts.length)}, is = JSON.stringify(says);
  if (is !== told) { told = is; app.tell({open: says}); }
}
export function resized() { clearTimeout(resizes); resizes = setTimeout(tellOpen, 300); }
export function tellAgain() { told = ''; if (S.open !== null) tellOpen(); else app.tell('leave'); }

export function enter(id, split) {
  const c = byId(id); if (!c) return;
  hushDrum(); settle(); closeKeys();
  const isNew = S.open === null;
  S.open = id;
  pages.replaceChildren(...c.parts.map(() => el('div', 'page')));
  look.remove('away'); $('drum').inert = !S.isWide; $('terminal').inert = false;
  show(split ?? (asks(id) ? c.parts.indexOf(best(c)) : 0), false);
  c.parts.forEach((_, i) => draw(i)); bottom();
  if (isNew) app.say('inside');
}

// From the drum in landscape the wheel goes there first: the terminal in front of it is the one that is open.
export function go(id, split) {
  if (S.isWide && inFront() !== id) turnToId(id);
  enter(id, split);
}

export function leave() {
  if (S.open === null) return;
  const id = S.open;
  endHearing(); settle(); changeWords(null); closeKeys();
  S.open = null; told = ''; app.tell('leave'); app.say('outside');
  look.add('away'); $('terminal').inert = true; $('drum').inert = false;
  comesBack(id);
}

// A tab that was tapped counts at once, not when the slide has arrived.
function show(i, smooth) {
  S.shown = i; aim = smooth ? i : null;
  pages.scrollTo({left: i * pages.clientWidth, behavior: smooth && !still ? 'smooth' : 'instant'});
  around(); tellOpen();
}

export function around() {
  const c = byId(S.open), p = now(); if (!p) return;
  changeWords(p.id);
  $('name').children[0].textContent = p.name;
  $('map').hidden = c.parts.length < 2;
  look.toggle('lone', c.parts.length < 2); look.toggle('asks', state(p) === 'asks' || undo()?.id === p.id);
  drawTabs(c);
  const rest = others(c.id), line = $('others');
  line.hidden = !rest.length; line.textContent = rest.length || '';
  line.setAttribute('aria-label', rest.length > 1 ? rest.length + ' others are looking for you' : 'One other is looking for you');
  const stands = $('name').children[1];
  stands.className = 'state ' + (isAway() ? 'grey' : tint(p));
  stands.replaceChildren(isAway() ? el('i', 'dot grey') : dot(p), isAway() ? 'Your Mac is away' : SAYS[state(p)] + ', ' + ago(p));
  drawDeck(); folds();
}

// The splits, each with its dot. They are made anew only when they say something else, so that none goes under a finger.
function drawTabs(c) {
  const is = [S.shown, ...c.parts.map(p => p.id + state(p) + p.name)].join('\n'); if (is === tabs) return;
  tabs = is;
  $('map').replaceChildren(...(c.parts.length > 1 ? c.parts : []).map((one, i) => {
    const b = el('button', i === S.shown ? 'on' : ''); b.type = 'button'; b.append(dot(one), one.name); b.onclick = () => { buzz(6); show(i, true); };
    return b; }));
  $('map').children[S.shown]?.scrollIntoView({block: 'nearest', inline: 'center'});
}

// Splits came or went while it was open. One that is gone leads to the drum, one split less to the first.
export function follow(was) {
  const c = byId(S.open); if (!c) return leave();
  const at = c.parts.findIndex(p => p.id === was);
  if (at < 0 || pages.children.length !== c.parts.length) return enter(c.id, Math.max(0, at));
  S.shown = at; around();
}

export function folds() {
  const {isFar, isNear, hasNewest} = far(), p = now();
  $('newest').hidden = !hasNewest;
  if (S.isWide || (p && state(p) === 'asks') || undo() || (p?.whole && p.what !== 'agent')) return look.remove('folded');
  if (!look.contains('folded') && isFar) look.add('folded');
  else if (look.contains('folded') && isNear) { look.remove('folded'); drawDeck(true); bottom(); }
}
onMove(folds);
$('newest').onclick = () => { buzz(8); newest(); };
$('back').onclick = leave;
$('others').onclick = () => { const next = others(S.open)[0]; if (next) go(next.id); };

pages.addEventListener('touchstart', () => { aim = null; }, {passive: true});
pages.addEventListener('scroll', () => {
  if (S.open === null) return;
  const i = Math.round(pages.scrollLeft / pages.clientWidth);
  if (aim !== null) { if (i === aim) aim = null; return; }
  clearTimeout(settles);
  if (i !== S.shown && i < byId(S.open).parts.length) settles = setTimeout(() => { if (S.open !== null) { S.shown = i; around(); tellOpen(); } }, 90);
});
listenTo(pages);
// A touch on a row of a choice takes it. It is deaf as long as the keys of that question are.
pages.addEventListener('click', e => {
  const p = now(), row = e.target.closest?.('.r'), key = $('deck').firstElementChild;
  if (!row || isAway() || !p?.ask || state(p) !== 'asks' || (key && isDeaf(key))) return;
  const n = choiceAt(row, p.ask);
  if (n !== null) { choose(p, n); bottom(); }
});
new ResizeObserver(() => { if (S.open !== null) staysLow(); }).observe(pages);

// From the first split, a swipe to the right leads back to the drum.
let swipe = null, pinch = null;
const apart = e => Math.hypot(e.touches[0].clientX - e.touches[1].clientX, e.touches[0].clientY - e.touches[1].clientY);
pages.addEventListener('touchstart', e => {
  swipe = e.touches.length === 1 && pages.scrollLeft < 2 ? e.touches[0] : null;
  if (e.touches.length === 2) { stopsFinger(); pinch = {from: apart(e), letters: S.letters}; }
}, {passive: true});
pages.addEventListener('touchend', e => {
  pinch = null; if (!swipe) return;
  const t = e.changedTouches[0], x = t.clientX - swipe.clientX, y = t.clientY - swipe.clientY;
  if (x > 70 && x > 2 * Math.abs(y)) leave();
}, {passive: true});
// Two fingers make the letters larger.
pages.addEventListener('touchmove', e => {
  if (!pinch || e.touches.length !== 2) return;
  e.preventDefault(); const to = Math.max(12, Math.min(24, Math.round(pinch.letters * apart(e) / pinch.from)));
  if (to !== S.letters) { setLetters(to); app.say('letters ' + to); buzz(4); }
}, {passive: false});
export function setLetters(to) {
  S.letters = to; lettersChanged();
  $('terminal').style.setProperty('--letters', to * (S.isWide ? .9 : 1) + 'px');
  if (S.open !== null) { byId(S.open)?.parts.forEach((_, i) => { const page = pages.children[i]; if (page) page.of = null; draw(i); }); resized(); }
}
$('terminal').inert = true;
