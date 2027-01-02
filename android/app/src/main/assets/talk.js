// The line of the open terminal, spoken or typed: what is heard, what it means, and the way to the terminal.
import {$, S, app, best, buzz, byId, el, isAway, now, says, state, still} from './base.js';
import {isShownFor, keysNow, press, showAll, showOnly} from './deck.js';
import {closeKeys} from './disc.js';
import {choiceOf, isDrum, keyOf, nameOf} from './means.js';
import {bottom, cursorAt} from './screen.js';
import {choose, key, line} from './sending.js';
import {go, leave} from './terminal.js';
import {fresh, isYoung} from './touch.js';

const SHORT = 350, LIGHTS = 520, HIGH = 150; // a touch shorter than this hears with free hands
const field = $('say'), talk = $('talk'), look = $('terminal').classList;
let whose = null, meant = null, dropped = null, noted = 0;
let hears = null; // since when it hears, with free hands or held, and what stood there before

export function note(text) { $('note').textContent = text; $('note').hidden = false; clearTimeout(noted); noted = setTimeout(() => { $('note').hidden = true; }, 3500); }

// The words stay with their split: to the drum and back, to another split, they still stand there.
export function changeWords(id) {
  if (whose === id) { if (S.words.has(id) && !field.value) { field.value = S.words.get(id); grow(); } return; }
  if (whose !== null) keepWords();
  whose = id; meant = null; dropped = null; field.value = S.words.get(id) || ''; grow();
}
function keepWords() { if (field.value && !meant) S.words.set(whose, field.value); else S.words.delete(whose); }
export function putWords(text) { meant = null; field.value = text; grow(); }
export function wordsMean(what) { if (meant && !what) field.value = ''; if (meant || what) { meant = what; grow(); } }

const SHUT = 'M6 6l12 12M18 6 6 18', BACK = 'M8.5 5 4 9.5 8.5 14M4.5 9.5H14a5 5 0 0 1 0 10H9';
function grow() {
  const has = field.value.length > 0 && !hears && !meant;
  if ($('send').hidden === has) fresh($('send'), talk, $('drop'), $('more'), $('write'), $('toggle'));
  $('send').hidden = !has; talk.hidden = has; $('more').hidden = !has; $('toggle').hidden = has;
  $('drop').hidden = !has && !dropped; $('write').hidden = has || !!dropped;
  $('drop').querySelector('path').setAttribute('d', has ? SHUT : BACK); $('drop').setAttribute('aria-label', has ? 'Throw it away' : 'Bring the words back');
  look.toggle('lined', has || (!!meant && meant.key === undefined)); look.toggle('meant', !!meant && meant.key !== undefined);
  [...$('deck').children].forEach((b, i) => b.classList.toggle('said', i === meant?.key));
  const p = now();
  if (isAway()) says($('send'), 'It waits', 'your Mac is away');
  else if (p) says($('send'), p.what === 'agent' ? 'Send' : 'Run', state(p) === 'asks' && p.what === 'agent' ? 'as your answer' : 'to ' + p.name);
  field.style.height = 'auto'; if (field.value) field.style.height = Math.min(HIGH, field.scrollHeight + 2) + 'px';
  if (whose !== null && !hears && !meant) keepWords();
  if (S.open !== null) bottom();
}
export const redrawLine = () => grow();

field.oninput = () => { meant = null; grow(); };
field.onfocus = () => { meant = null; closeKeys(); look.add('typing'); grow(); };
field.onblur = () => { look.remove('typing'); if (S.open !== null) bottom(); };
export const leaveField = () => field.blur();
// The return key of the keyboard sends, also from those that give no name of the key.
field.addEventListener('beforeinput', e => { if (e.inputType === 'insertLineBreak') { e.preventDefault(); enterLine(); } });
$('form').onsubmit = e => { e.preventDefault(); enterLine(); };
$('write').onclick = () => { look.add('typing'); field.focus(); };
for (const id of ['send', 'toggle']) $(id).addEventListener('pointerdown', e => e.preventDefault()); // the keyboard stays

// The line goes to the terminal; without words that is Return alone.
export function enterLine() {
  const p = now(); if (!p) return;
  if (isAway()) return note('Your Mac is away. Your words stay here.');
  const text = field.value.trim(), from = field.getBoundingClientRect();
  buzz(10);
  if (!text) return key(p, 'enter');
  // Words that are a choice take it. Those that stand below the keys they could mean go as they are.
  const is = isAsked(p) && !isShownFor(text) ? choiceOf(text, p.ask.choices) : null;
  if (is?.either) return whichOne(is.either, text);
  dropped = null; field.value = ''; grow(); showAll();
  if (is) choose(p, is.one); else line(p, text);
  flies(text, from);
}
const isAsked = p => state(p) === 'asks' && !!p.ask;

// Two choices could be meant: nothing is sent, and those are the keys above the words.
export function whichOne(ns, text) {
  const isAll = ns.length === now().ask.choices.length;
  meant = null; field.value = isAll ? '' : text; grow();
  if (isAll) showAll(); else showOnly(ns, text);
  note('Which one do you mean?');
}

// What was typed is seen to go up into the terminal.
function flies(text, from) {
  const to = cursorAt(); if (still || !to) return;
  const one = el('div', 'flies', text); one.style.left = from.left + 22 + 'px'; one.style.top = from.top + 18 + 'px'; document.body.append(one);
  one.animate([{}, {transform: `translate(${to.left - from.left - 22}px,${to.top - from.top - 18}px)`, opacity: .4}], {duration: 300, easing: 'cubic-bezier(.3,.8,.3,1)', fill: 'forwards'}).onfinish = () => one.remove();
}

$('drop').onclick = () => {
  buzz(8);
  if (!field.value && dropped) { const back = dropped; clearTimeout(back.ends); dropped = null; return putWords(back.text); }
  dropped = {text: field.value, ends: setTimeout(() => { dropped = null; grow(); }, 4000)}; meant = null; field.value = ''; grow();
};

// ---- speaking: hold, speak, let go ----

$('hears').append(...[0, .2, .45, .1, .35].map(late => { const i = el('i'); i.style.animationDelay = -late + 's'; return i; }));

function listen(isFree, ahead = '') {
  clearTimeout(noted); $('note').hidden = true; closeKeys(); field.blur();
  showAll(); hears = {since: Date.now(), isFree, ahead, p: now()}; meant = null; dropped = null; field.value = ahead; field.readOnly = true; buzz(18);
  look.add('hears'); $('hears').hidden = false; field.placeholder = 'Listening'; face(); grow();
  app.say(isFree ? 'listen free' : 'listen');
}
const face = () => says(talk, S.isWide ? (hears.isFree ? 'Tap' : 'Let go') : hears.isFree ? 'Tap to end' : 'Let go to end');
function letGo() { if (hears && !hears.isOver) { hears.isOver = true; app.say('hush'); } }

// It ends without words, also when the terminal is left.
export function endHearing() { if (!hears) return; app.say('forget'); const {ahead} = hears; over(); field.value = ahead; grow(); }
function over() {
  hears = null; look.remove('hears'); $('hears').hidden = true; field.readOnly = false; field.placeholder = 'Type here'; says(talk, 'Hold to talk');
}

const upper = text => text.charAt(0).toUpperCase() + text.slice(1);
export function heard({text, done}) {
  if (!hears) return;
  const {ahead, p} = hears, asWord = p.what !== 'agent' ? text : upper(text);
  if (!done) { field.value = [ahead, text].filter(Boolean).join(' '); if (text) buzz(3); return grow(); }
  over(); buzz([12, 30, 12]);
  if (!text.trim()) { field.value = ahead; grow(); return note('I heard nothing. Hold, speak, let go.'); }
  if (ahead) { field.value = ahead + ' ' + text; return grow(); }
  const what = understood(text);
  if (what?.either) return whichOne(what.either, asWord);
  field.value = what ? what.t : asWord; meant = what; grow();
  // A touch in this time ends it: then what is meant is another thing.
  if (what) setTimeout(() => { if (meant !== what || S.open === null) return; wordsMean(null); what.does(); }, LIGHTS);
}
export function deaf(why) {
  if (!hears) return;
  const {ahead} = hears; over(); field.value = ahead; grow();
  if (why !== 'asks') note(why === 'nothing' ? 'I heard nothing. Hold, speak, let go.' : 'Your phone cannot write down what you say just now.');
}

// A key of the moment, or a command to Draken; else it is words for this terminal. A shell has commands of its own.
function understood(text) {
  const p = now(), keys = keysNow(), isShell = p.what !== 'agent' && !p.whole;
  const is = isAsked(p) ? choiceOf(text, p.ask.choices) : null;
  if (is?.either) return is;
  const at = is ? is.one : isShell || isAsked(p) ? null : keyOf(text, keys.map(k => k.t));
  if (at !== null) return {t: keys[at].t, key: at, does: () => press(at)};
  if (isDrum(text)) return S.isWide ? null : {t: 'Back to the drum', does: leave};
  return opens(text);
}
export function opens(text) {
  const all = S.clusters.flatMap(c => c.parts.map((p, split) => ({id: c.id, split, name: p.name, stands: state(best(c))})));
  const at = nameOf(text, all.map(one => one.name)), one = at === null ? null : all[at];
  return one && {t: 'Open ' + one.name, does: () => { if (byId(one.id)) go(one.id, one.split); }};
}

talk.onpointerdown = e => {
  e.preventDefault(); talk.setPointerCapture(e.pointerId);
  if (!hears) listen(false); else if (!isYoung(hears.since)) letGo();
};
talk.onpointerup = () => {
  if (!hears || hears.isFree || hears.isOver) return;
  if (Date.now() - hears.since > SHORT) return letGo();
  hears.isFree = true; app.say('free'); face();
};
talk.onpointercancel = letGo; talk.oncontextmenu = e => e.preventDefault();
// A reader of the screen presses without holding.
talk.onclick = e => { if (e.detail) return; if (hears) letGo(); else listen(true); };
$('more').onclick = () => listen(true, field.value);
