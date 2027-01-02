// The drum hears too: a choice of the card in front, a command to Draken, or words for the agent on that card.
import {$, S, app, asking, best, buzz, byId, isAway, now, says, state} from './base.js';
import {answerHere, inFront, turnToId} from './drum.js';
import {choiceOf, plainly} from './means.js';
import {undo} from './sending.js';
import {opens, whichOne} from './talk.js';
import {go} from './terminal.js';
import {fresh, isYoung} from './touch.js';

const SHORT = 350, LIGHTS = 520, talk = $('dtalk'), send = $('dsend'), hint = 'Say \u201cnext\u201d, \u201copen build\u201d or \u201cnew terminal\u201d';
let hears = null, to = null, noted = 0, makes = () => {};
export function begin(newTerminal) { makes = newTerminal; }

export function dNote(text, lasts) { clearTimeout(noted); $('dline').textContent = text; $('dline').hidden = !text; if (lasts) noted = setTimeout(() => dNote(to?.text || ''), lasts); }

export function dFace() {
  if (to && !byId(to.id)) { to = null; dNote(''); }
  const has = !!to, canUndo = !!undo() && S.open === null;
  if (send.hidden === has) fresh(send, talk);
  if ($('undo').hidden === canUndo) fresh($('undo'));
  $('undo').hidden = !canUndo;
  send.hidden = !has; talk.hidden = has; $('ddrop').hidden = !has; $('calls').hidden = has || canUndo;
  $('drum').classList.toggle('dhears', !!hears); talk.querySelector('.bars').hidden = !hears;
  if (has) says(send, isAway() ? 'It waits' : 'Send', isAway() ? 'your Mac is away' : 'to ' + byId(to.id).name + (state(best(byId(to.id))) === 'asks' ? ', as answer' : ''));
}

function listen(isFree) {
  hears = {since: Date.now(), isFree}; to = null; buzz(18); dNote('Listening'); says(talk, isFree ? 'Tap to end' : 'Let go to end'); dFace();
  app.say(isFree ? 'listen free' : 'listen');
}
function letGo() { if (hears && !hears.isOver) { hears.isOver = true; app.say('hush'); } }
function over() { hears = null; says(talk, 'Hold to talk'); }
// Into a terminal, or out of sight: what was being heard is of no use.
export function hushDrum() { if (hears) { app.say('forget'); over(); } to = null; dNote(''); dFace(); }

function understood(text) {
  const said = plainly(text), id = inFront(), p = id && best(byId(id));
  const is = p && state(p) === 'asks' && p.ask ? choiceOf(text, p.ask.choices) : null;
  if (is?.either) return {t: 'Which one do you mean?', does: () => { go(id, byId(id).parts.indexOf(best(byId(id)))); if (now()?.ask) whichOne(is.either, text); }};
  if (is) return {t: p.ask.choices[is.one], does: () => answerHere(id, is.one)};
  if (said === 'next') return {t: 'Next', does: () => { const next = asking().find(c => c.id !== id); if (next) turnToId(next.id); }};
  if (said === 'new terminal') return {t: 'New terminal', does: makes};
  return opens(text);
}

export function heard({text, done}) {
  if (!hears) return;
  if (!done) { if (text) { dNote(text); buzz(3); } return; }
  over(); buzz([12, 30, 12]);
  if (!text.trim()) return missed('nothing');
  const what = understood(text), id = inFront();
  if (what) { dNote(what.t); setTimeout(() => { dNote(''); if (S.open === null) what.does(); }, LIGHTS); }
  else if (id && best(byId(id)).what === 'agent') { to = {id, text: text.charAt(0).toUpperCase() + text.slice(1)}; dNote(to.text); }
  else dNote(hint, 3500);
  dFace();
}
function missed(why) { dNote(why === 'nothing' ? 'I heard nothing. Hold, speak, let go.' : 'Your phone cannot write down what you say just now.', 3500); dFace(); }
export function deaf(why) { if (!hears) return; over(); if (why === 'asks') { dNote(''); dFace(); } else missed(why); }

talk.onpointerdown = e => {
  e.preventDefault(); talk.setPointerCapture(e.pointerId);
  if (!hears) listen(false); else if (!isYoung(hears.since)) letGo();
};
talk.onpointerup = () => {
  if (!hears || hears.isFree || hears.isOver) return;
  if (Date.now() - hears.since > SHORT) return letGo();
  hears.isFree = true; app.say('free'); says(talk, 'Tap to end');
};
talk.onpointercancel = letGo; talk.oncontextmenu = e => e.preventDefault();
talk.onclick = e => { if (e.detail) return; if (hears) letGo(); else listen(true); };
$('ddrop').onclick = () => { to = null; dNote(''); dFace(); buzz(8); };
send.onclick = () => { if (isAway() || !to) return; const {id, text} = to; to = null; dNote(''); answerHere(id, null, text); dFace(); };
