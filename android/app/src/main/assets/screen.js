// The screen of a terminal as the Mac says it stands there: its rows, its cursor, and how a finger moves it. The Mac
// scrolls; the page moves only what the keys and the keyboard have pushed out of sight.
import {$, S, app, byId, drawn, el, now} from './base.js';

const screens = new Map(); // by the number of the terminal or split
const PAD = 12, EDGE = 10, LEAST = [20, 5]; // as in page.css: above and below the rows, and beside them
const FAR = 220, NEAR = 24, NEWEST = 120; // so many px up fold the keys away, bring them back, show the way down
const RESERVED = 2 * 58 + 11 + 15; // two rows of keys of the moment
let letter = null;

// The width of a letter and the height of a row, by the letters in force.
function measured() {
  if (!letter) {
    const probe = el('div', 'page'), row = el('div', 'r', '0'.repeat(50)); row.style.display = 'inline-block';
    probe.style.cssText = 'position:absolute;visibility:hidden;width:auto'; probe.append(row); $('terminal').append(probe);
    const {width, height} = row.getBoundingClientRect(); letter = {wide: width / 50 || 8.4, high: height || 18}; probe.remove();
  }
  return letter;
}
export function lettersChanged() { letter = null; }

// As many columns and rows as are seen with the keyboard and the disc closed.
let tall = 0, wideThen = null;
export function size(splits) {
  const {wide, high} = measured(), main = document.querySelector('main'), box = main.getBoundingClientRect();
  if (wideThen !== box.width) { wideThen = box.width; tall = 0; }
  tall = Math.max(tall, box.height); // the keyboard makes the page lower, and is no reason for another size
  // The wheel is as wide as page.css has it, also while it is out of the way of the keyboard.
  const wheel = main.classList.contains('tablet') ? 232 : 152;
  const across = S.isWide ? box.width - wheel - 88 : box.width;
  const down = S.isWide ? tall - 62 - 88 : tall - $('top').offsetHeight - (splits > 1 ? 66 : 0) - RESERVED - 74 - 24 - 2 - PAD;
  const [columns, rows] = [Math.floor((across - 2 * EDGE) / wide), Math.floor((down - PAD) / high)];
  return [Math.max(LEAST[0], columns), Math.max(LEAST[1], rows)];
}

const hex = number => '#' + number.toString(16).padStart(6, '0');
// Letters that the font has at the width of its others. All else stands in cells of its own, so that the columns stay.
const EVEN = /([\u0020-\u024f\u0370-\u04ff\u2010-\u2027\u2030-\u205e\u20a0-\u20bf\u2190-\u2193\u2500-\u259f]+)/;
// A letter with the marks that stand on it is one sign.
const signs = text => (text.match(/\P{M}\p{M}*/gu) || []).map(one => [one, true]);
const pieces = (text, isWide) => isWide || /\p{M}/u.test(text) ? signs(text) : text.split(EVEN).flatMap((one, at) => !one ? [] : at % 2 ? [[one, false]] : signs(one));

function run({t, i, p, s = 0}, into) {
  const cls = [s & 1 && 'b', s & 2 && 'i', s & 4 && 'u', s & 8 && 'x'].filter(Boolean).join(' '), isWide = (s & 16) > 0;
  for (const [piece, isSign] of pieces(drawn(t), isWide)) {
    const one = el('span', isSign ? 'g ' + (isWide ? 'two ' : '') + cls : cls, piece);
    if (i !== undefined) one.style.color = hex(i);
    if (p !== undefined) one.style.background = hex(p);
    into.append(one);
  }
}
// Takes what the Mac says is new, and draws it when that split is open.
export function hear(news) {
  const is = news.is_whole || !screens.has(news.id) ? {rows: Array.from({length: news.count}, () => [])} : screens.get(news.id);
  for (const [at, row] of news.rows) is.rows[at] = row;
  Object.assign(is, {id: news.id, columns: news.columns, cursor: news.cursor, back: news.back, ink: news.ink, paper: news.paper});
  is.changed = news.is_whole || !is.changed ? null : new Set([...is.changed, ...news.rows.map(([at]) => at)]);
  screens.set(news.id, is);
  const part = byId(S.open)?.parts.findIndex(p => p.id === news.id) ?? -1;
  if (part >= 0) draw(part);
}

const pageOf = part => $('pages').children[part];
const shown = () => ({page: pageOf(S.shown), screen: screens.get(now()?.id)});

// Draws the rows of a split: those that changed, and all of them on a page that shows another screen.
export function draw(part) {
  const page = pageOf(part), is = screens.get(byId(S.open)?.parts[part]?.id);
  if (!page || !is) return;
  const wasLow = page.isLow ?? true;
  const isNew = page.of !== is || page.lines?.length !== is.rows.length;
  if (isNew) { page.of = is; page.lines = is.rows.map(() => el('div', 'r')); page.cursor = el('i', 'cursor'); page.replaceChildren(...page.lines, page.cursor); }
  page.style.color = hex(is.ink); page.style.background = hex(is.paper);
  page.lines.forEach((line, at) => {
    if (!isNew && is.changed && !is.changed.has(at)) return;
    line.replaceChildren(); is.rows[at].forEach(one => run(one, line));
  });
  is.changed = new Set();
  // What is blank at the end is not there: the last row that says something stands right above the keys.
  const used = Math.max(is.rows.findLastIndex(row => row.length), is.cursor?.[0] ?? 0);
  page.lines.forEach((line, at) => { line.hidden = at > used; });
  const {wide, high} = measured(), at = is.cursor;
  page.cursor.hidden = !at || is.back > 0;
  if (at) Object.assign(page.cursor.style, {left: EDGE + at[1] * wide + 'px', top: PAD + at[0] * high + 'px', width: wide + 'px', height: high + 'px', background: hex(is.ink)});
  if (wasLow || isNew) low(page, is);
}

// To the newest line, but never so far that the cursor is out of sight.
function low(page, is) {
  page.isLow = true; page.scrollTop = page.scrollHeight;
  const top = PAD + (is?.cursor?.[0] ?? Infinity) * measured().high;
  if (top < page.scrollTop) page.scrollTop = Math.max(0, top - PAD);
}
// The keys above the line came or went: who read the newest line still does.
export function staysLow() { const {page, screen} = shown(); if (page?.isLow) low(page, screen); }
export function bottom() { const {page, screen} = shown(); if (page) low(page, screen); }

// ---- a finger moves it ----

let rest = 0, owed = 0, sends = 0, running = 0, moved = () => {};
export function onMove(does) { moved = does; }
function scrolls(rows) {
  owed += rows;
  sends ||= setTimeout(() => { sends = 0; const id = now()?.id; if (id && owed) app.tell({scroll: {id, rows: owed}}); owed = 0; }, 40);
}
// By so many px, above zero is down: to what was before.
function moveBy(by) {
  const {page, screen} = shown();
  if (!page || !screen) return;
  const here = page.scrollTop, end = page.scrollHeight - page.clientHeight;
  // First what lies hidden on the phone, and on the way back first what the Mac has scrolled.
  const own = by > 0 ? Math.min(by, here) : screen.back > 0 ? 0 : Math.max(by, here - end);
  page.scrollTop = here - own; page.isLow = page.scrollTop > end - NEAR; rest += by - own;
  const rows = Math.trunc(rest / measured().high);
  if (rows) { rest -= rows * measured().high; scrolls(rows); }
  moved();
}
function runOut(speed) {
  cancelAnimationFrame(running); let last = performance.now();
  const go = time => { const dt = Math.min(40, time - last); last = time; speed *= Math.exp(-dt / 325); if (Math.abs(speed) < .05) return; moveBy(speed * dt); running = requestAnimationFrame(go); };
  if (Math.abs(speed) > .25) running = requestAnimationFrame(go);
}
export function newest() {
  const {screen} = shown(), id = now()?.id;
  cancelAnimationFrame(running); rest = 0;
  if (id && screen?.back) app.tell({scroll: {id, rows: -screen.back}});
  bottom(); moved();
}

// How far the finger has gone up from the newest line, in px, and what follows from it.
export function far() {
  const {page, screen} = shown(); if (!page) return {isFar: false, isNear: true, hasNewest: false};
  const by = (screen?.back || 0) * measured().high + page.scrollHeight - page.scrollTop - page.clientHeight;
  return {isFar: by > FAR, isNear: by < NEAR, hasNewest: by >= NEWEST};
}

// The choice of a question whose row this is. The row has to show its number: what the Mac says of a card and of a
// screen does not come at the same moment.
export function choiceAt(row, ask) {
  const {page, screen} = shown(), lines = page?.lines || [], back = screen?.back || 0, at = lines.indexOf(row) - back;
  const n = (ask.lines || []).findIndex(([first, last]) => at >= first && at <= last);
  const shows = n < 0 ? '' : lines[ask.lines[n][0] + back]?.textContent || '';
  return lines.includes(row) && new RegExp(`(^|\\D)${n + 1}[.)]\\s`).test(shows) ? n : null;
}

let finger = null;
export const stopsFinger = () => { finger = null; };
export function listenTo(pages) {
  pages.addEventListener('touchstart', e => {
    cancelAnimationFrame(running);
    finger = e.touches.length === 1 ? {y: e.touches[0].clientY, x: e.touches[0].clientX, goes: false, trail: []} : null;
  }, {passive: true});
  pages.addEventListener('touchmove', e => {
    if (!finger || e.touches.length !== 1) return;
    const {clientX: x, clientY: y} = e.touches[0];
    if (!finger.goes && Math.abs(y - finger.y) < 8) return;
    if (!finger.goes && Math.abs(x - finger.x) > Math.abs(y - finger.y)) { finger = null; return; }
    if (!finger.goes) { finger.goes = true; finger.y = y; rest = 0; }
    finger.trail.push([e.timeStamp, y]); if (finger.trail.length > 5) finger.trail.shift();
    moveBy(y - finger.y); finger.y = y;
  }, {passive: true});
  const end = e => {
    const was = finger; finger = null;
    if (!was?.goes || was.trail.length < 2) return;
    const [t, y] = was.trail[0], late = e.timeStamp - was.trail.at(-1)[0] > 60;
    runOut(late ? 0 : (was.y - y) / Math.max(1, was.trail.at(-1)[0] - t));
  };
  pages.addEventListener('touchend', end, {passive: true});
  pages.addEventListener('touchcancel', () => { finger = null; }, {passive: true});
}

// Where the cursor stands on the glass: what was typed is seen to go there.
export function cursorAt() { const {page} = shown(); return page?.cursor && !page.cursor.hidden ? page.cursor.getBoundingClientRect() : null; }

// A split that was closed, and all of them when nothing of a terminal may stay.
export function forget(all) { for (const id of screens.keys()) if (!all.has(id)) screens.delete(id); }
