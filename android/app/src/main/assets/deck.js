// The keys of the moment: what can be done with the open terminal just now, four at most but for a question.
import {$, S, buzz, el, isAway, now, state} from './base.js';
import {choose, key, line, others, stop, takeBack, undo} from './sending.js';
import {bottom} from './screen.js';
import {putWords, wordsMean} from './talk.js';
import {go} from './terminal.js';
import {fresh, holdable, isOnKey, onLift} from './touch.js';

const SHELL = ['git status', 'git diff', 'git log', 'ls'];
let drawn = '', keys = [];
let which = null; // the choices of a question that could be meant by these words of the operator

// Only the keys of these choices, until one is touched, the question changes or something else is said.
export function showOnly(ns, text) { const p = now(); which = {id: p.id, of: p.ask.choices.join('\n'), ns, text}; drawDeck(); }
export function showAll() { which = null; drawDeck(); }
export const isShownFor = text => which?.text === text;

function ofAsk(p) {
  const all = p.ask.choices.map((t, n) => ({t, cls: n + 1 === p.ask.at ? 'on' : '', does: () => { if (which) putWords(''); which = null; choose(now(), n); bottom(); }}));
  return which ? [...which.ns.map(n => all[n]), {t: 'All choices', does: () => { buzz(8); which.ns = all.map((_, n) => n); drawDeck(); }}].slice(0, which.ns.length < all.length ? undefined : -1) : all;
}

const goes = text => ({t: text, does: () => { line(now(), text, ''); bottom(); }});
// A command for a shell cannot be taken back: it stands there until Send runs it.
const stands = text => ({t: text, cls: 'code', does: () => { putWords(text); buzz(8); }});
const types = (t, name, small) => ({t, small, does: () => { buzz(8); key(now(), name); }});

function ofShell(p, on) {
  const sent = S.sent.get(p.id) || [];
  if (state(p) === 'failed') return [stands(sent[0] || 'ls'), stands('git status'), ...on];
  return [...[...new Set([...SHELL, ...sent])].slice(0, 4 - on.length).map(stands), ...on];
}

function ofAgent(p, on) {
  const says = {
    failed: ['Try again', 'What went wrong?'], stopped: ['Go on', 'Do it another way'],
    quiet: ['Read this project', 'What is left to do?'], ended: []
  }[state(p)];
  if (says) return [...says.map(goes), ...on];
  return [goes('Show me what changed'), goes('Commit it'), goes('Run the tests'), on[0] || goes('Go on')];
}

function moment() {
  const p = now(), next = others(S.open)[0], stands = state(p);
  if (which && (stands !== 'asks' || which.id !== p.id || which.of !== p.ask?.choices.join('\n'))) which = null;
  const on = next ? [{t: 'Next', small: next.name + ' needs you', cls: 'next', does: () => { buzz(12); go(next.id); }}] : [];
  if (undo()?.id === p.id) return [{t: 'Undo', small: undo().what, cls: 'undo', from: Date.now() - undo().at, does: takeBack}, ...on];
  if (p.whole && p.what !== 'agent') return [types('Page up', 'page_up'), types('Page down', 'page_down'), types('Close', 'quit', 'q')];
  if (stands === 'asks' && p.ask) return ofAsk(p);
  if (stands === 'ended') return [types('Start it again', 'enter'), ...on];
  if (stands === 'working' || (stands === 'asks' && p.what !== 'agent')) return [{t: 'Stop', small: 'hold', cls: 'halt', holds: () => stop(now())}, ...on];
  if (stands === 'asks') return [types('Enter', 'enter'), types('Esc', 'esc'), ...on];
  return p.what === 'agent' ? ofAgent(p, on) : ofShell(p, on);
}

export const keysNow = () => keys;

// They change only when what they say changes, and never under a finger.
export function drawDeck(again = false) {
  if (S.open === null || isOnKey() || !now()) return;
  const next = moment(), is = [S.open, S.shown, ...next.flatMap(k => [k.t, k.small, k.cls])].join('\n');
  keys = next; $('terminal').classList.toggle('which', !!which);
  if (is === drawn && !again) return;
  drawn = is; wordsMean(null);
  const deck = $('deck');
  deck.className = keys.some(k => k.t.length > 22) && !S.isWide ? 'long' : '';
  deck.replaceChildren(...keys.map((k, at) => {
    const b = el('button', 'key ' + (k.cls || ''), k.t); b.type = 'button';
    if (k.from !== undefined) b.style.setProperty('--from', -k.from + 'ms');
    if (k.small) b.append(el('small', '', k.small));
    if (k.holds) holdable(b, () => keys[at]?.holds?.(), buzz); else b.onclick = () => press(at);
    return b; }));
  fresh(...deck.children);
}

// Done as if it had been touched: also by a word that says it.
export function press(at) {
  const k = keys[at]; if (!k || isAway()) return;
  wordsMean(null); (k.does || k.holds)();
}
onLift(() => drawDeck());
