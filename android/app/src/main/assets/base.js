// What every part of the page needs: the terminals as the Mac says they are, what the phone knows on top of that, and
// the one door to the app.
export const $ = id => document.getElementById(id);
export const still = matchMedia('(prefers-reduced-motion:reduce)').matches;
export const mod = (a, n) => ((a % n) + n) % n;
export const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
// Marks of agents that no font of Android has as a letter: there they are coloured pictures, or empty boxes.
const HAS = {'\u23fa': '\u25cf', '\u23f5': '\u25b6', '\u23f4': '\u25c0', '\u23f6': '\u25b2', '\u23f7': '\u25bc', '\u23f8': '\u2016', '\u23f9': '\u25a0'};
export const drawn = text => text.replace(/[\u23f4-\u23fa]/g, one => HAS[one]);
// Before the first touch the page may not: it would only be told so.
export const buzz = how => { if (navigator.userActivation?.hasBeenActive ?? true) navigator.vibrate?.(how); };

export const DRAKEN = 0, HELD = 4000; // the place of Draken's own screen, and so long something can be taken back
const MIN = 60000;

export const S = {
  clusters: [], phrase: '', began: 0, runs: 0, // began: when Draken began, by the clock of this phone; runs: so long
  stage: 'seek', isWide: false, letters: 14,
  open: null, shown: 0, // the terminal that is open, and which of its splits
  over: new Map(), // how a terminal stands by what was just done here, until the Mac says something else
  words: new Map(), sent: new Map() // the unsent words of each split, and the lines that were sent to it, newest first
};

// The app: single words for itself, and messages for the Mac. Later is in four seconds, unless it is taken back.
export const app = {
  say: word => window.Phone?.say(word),
  tell: message => window.Phone?.tell(JSON.stringify(message)),
  later: message => window.Phone?.later(JSON.stringify(message)),
  now: () => window.Phone?.now(),
  back: () => window.Phone?.back() ?? false
};

// One split speaks for its terminal: the first one in this order, and of two that ask the one that waits longer.
const RANK = {asks: 0, failed: 1, working: 2, ended: 3, stopped: 3, done: 3, quiet: 4};
// Green works, yellow needs the operator, red has stopped. Grey is a shell that waits for a command.
const TINT = {asks: 'yellow', failed: 'red', working: 'green', ended: 'red', stopped: 'red', done: 'red', quiet: 'grey'};
export const SAYS = {asks: 'Needs you', failed: 'Failed', working: 'Working', ended: 'Ended', stopped: 'Stopped', done: 'Done', quiet: 'Quiet'};

const own = p => S.over.get(p.id);
export const state = p => own(p)?.state ?? p.state;
export const since = p => own(p)?.since ?? p.since_ms;
export const tint = p => TINT[state(p)];
const clock = () => Date.now() - S.began;
export const ago = p => { const m = Math.floor((clock() - since(p)) / MIN); return m < 1 ? 'just now' : m < 60 ? m + ' min' : Math.floor(m / 60) + ' h ' + m % 60 + ' min'; };
export const dot = p => el('i', 'dot ' + tint(p) + (state(p) === 'done' ? ' tick' : ''));

export const byId = id => S.clusters.find(c => c.id === id);
export const best = c => [...c.parts].sort((a, b) => RANK[state(a)] - RANK[state(b)] || since(a) - since(b))[0];
export const asks = id => { const c = byId(id); return !!c && state(best(c)) === 'asks'; };
export const asking = () => S.clusters.filter(c => asks(c.id)).sort((a, b) => since(best(a)) - since(best(b)));
export const now = () => byId(S.open)?.parts[S.shown];
export const isAway = () => S.stage === 'away';

// The Mac has not heard of it yet, but here it stands so: until the Mac says something else of it, or for a while.
export function stands(p, state, lasts = Infinity) {
  S.over.set(p.id, {state, since: clock(), was: p.state + p.since_ms, until: Date.now() + lasts});
}
export function forget() {
  let has = false;
  const all = new Map(S.clusters.flatMap(c => c.parts).map(p => [p.id, p]));
  for (const [id, over] of S.over) {
    const p = all.get(id);
    if (!p || p.state + p.since_ms !== over.was || Date.now() > over.until) { S.over.delete(id); has = true; }
  }
  return has;
}

// The text of a button, with what it says below in small letters.
export const says = (b, text, small) => { const t = b.querySelector('.t'); t.replaceChildren(text); if (small) t.append(el('small', '', small)); };
