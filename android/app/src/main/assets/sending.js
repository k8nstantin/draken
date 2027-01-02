// What goes to the Mac. An answer and a line for an agent wait four seconds with the app and can be taken back; what
// goes to a shell goes at once, and so do single keys.
import {S, app, asks, best, buzz, byId, HELD, stands, state} from './base.js';

const KNOWS = 7000; // after so long the Mac has said how it stands, also where nothing came of it
let pending = null;
export const undo = () => pending;
let changed = () => {}, says = () => {};
export function begin(on) { ({changed, says} = on); }

// It can be taken back no more: the app gives it to the Mac now.
export function settle() {
  if (!pending) return;
  clearTimeout(pending.ends); pending = null; app.now();
}

function later(p, message, what, words = '') {
  settle();
  const id = p.id;
  pending = {id, what, words, at: Date.now(), ends: setTimeout(() => { pending = null; changed(); }, HELD)};
  stands(p, 'working', KNOWS); buzz(16);
  app.later(message); changed();
}

export function takeBack() {
  if (!pending) return;
  const {id, words, ends} = pending;
  clearTimeout(ends); pending = null;
  if (!app.back()) says('It was sent already');
  else { S.over.delete(id); if (words) S.words.set(id, words); }
  buzz(12); changed();
}

const asked = ({text, choices}) => ({text, choices});
export function choose(p, n) {
  waits.delete(p.id);
  later(p, {answer: {id: p.id, asked: asked(p.ask), with: {choice: n + 1}}}, p.ask.choices[n]);
}

// A line of the operator: `words` are those that stand unsent again when it is taken back.
export function line(p, text, words = text) {
  waits.set(p.id, text);
  if (p.what !== 'agent') { settle(); keep(p, text); return app.tell({type: {id: p.id, text}}); }
  if (state(p) === 'asks' && p.ask) later(p, {answer: {id: p.id, asked: asked(p.ask), with: {words: text}}}, text, words);
  else later(p, {type: {id: p.id, text}}, text, words);
}
const waits = new Map(); // the words of the last line to each terminal, until it is known what came of them

function keep(p, text) { S.sent.set(p.id, [text, ...(S.sent.get(p.id) || []).filter(one => one !== text)].slice(0, 9)); }

export function key(p, name) { settle(); app.tell({key: {id: p.id, key: name}}); }

// Esc ends what an agent does, Ctrl C any other program.
export function stop(p) {
  if (pending?.id === p.id) { // it had not gone out yet
    clearTimeout(pending.ends); pending = null; app.back(); S.over.delete(p.id);
  }
  key(p, p.what === 'agent' ? 'esc' : 'interrupt');
  stands(p, 'stopped'); changed();
}

// What the Mac says of what was wanted.
export function came(said) {
  const id = said.not_answered ?? said.not_sent ?? said.busy;
  if (id === undefined) return;
  S.over.delete(id);
  if (said.not_sent !== undefined && waits.get(id)) S.words.set(id, waits.get(id));
  const here = S.open !== null && byId(S.open)?.parts.some(p => p.id === id);
  if (said.busy !== undefined) says('The program is not reading: nothing more is sent to it');
  else says((said.not_answered !== undefined ? 'Not answered' : 'Not sent') + (here ? ': look at the question' : ': open it'));
  changed(id);
}

// It did not go, since the Mac is away: what was typed stands there again, and a question is asked as before.
export function stayed({type, answer}) {
  const id = type?.id ?? answer?.id, words = type?.text ?? answer?.with.words;
  if (id === undefined) return;
  S.over.delete(id); if (words) S.words.set(id, words);
  says('Not sent: your Mac is away'); changed(id);
}

// The next one that needs the operator, besides this one.
export const others = id => S.clusters.filter(c => c.id !== id && asks(c.id)).sort((a, b) => best(a).since_ms - best(b).since_ms);
