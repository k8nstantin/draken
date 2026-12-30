// Draken's own screen, on the drum and large in landscape: the octopus, the phrase of the Mac, and the counts.
import {$, DRAKEN, S, el, still, tint} from './base.js';

const HALF = ['.....####', '...######', '..#######', '.########', '.########', '.########', '..#######', '...######', '.#.#.##.#', '#..#.#..#', '#.#..#.#.', '.#.#..#.#', '.#..#.#..', '..#..#..#'];
const EYES = [[3, 4], [6, 2], [6, 5], [10, 2], [10, 5], [13, 4]];
const inBody = (x, y) => HALF[y]?.[x < 9 ? x : 17 - x] === '#';
let card = null;

export function own(newTerminal, turnToTint) {
  const canvas = id => { const c = el('canvas'); c.width = 220; c.height = 180; c.id = id; return c; };
  const parts = () => [el('h1', '', 'Draken'), el('p', 'own', 'AI 大师 · 孙子 Sun Tzu'), el('p', 'phrase')];
  const made = el('button', '', 'New terminal'), begins = el('button', 'made press', 'New terminal'), side = el('div');
  card = el('div', 'card draken'); card.dataset.id = DRAKEN; made.id = 'new';
  card.append(canvas('octopus'), ...parts(), el('p', 'report'), el('div', 'tallies'), made, el('div', 'shade'));
  begins.type = 'button'; begins.onclick = newTerminal;
  side.append(...parts(), el('div', 'tallies'), begins); $('home').append(canvas('large'), side);
  side.onclick = e => { const t = e.target.closest('.tally'); if (t) turnToTint(t.dataset.tint); };
  return card;
}

export function words() {
  const all = S.clusters.flatMap(c => c.parts), many = (n, word) => n + ' ' + word + (n === 1 ? '' : 's');
  card.querySelector('.report').textContent = many(S.clusters.length, 'terminal') + ' \u00b7 ' + many(all.length - S.clusters.length, 'split') + ' \u00b7 ' + all.filter(p => p.virtual).length + ' virtual';
  for (const place of [card, $('home')]) {
    place.querySelector('.phrase').textContent = S.phrase && '\u201c' + S.phrase + '\u201d';
    place.querySelector('.tallies').replaceChildren(...[['yellow', 'need you'], ['green', 'working'], ['red', 'stopped']].map(([colour, says]) => {
      const n = all.filter(p => tint(p) === colour).length, t = el('div', 'tally ' + colour), b = el('b');
      t.dataset.tint = colour; b.append(el('i', 'dot'), n); t.append(b, n === 1 && colour === 'yellow' ? 'needs you' : says); return t; }));
  }
}

// The octopus as the Mac draws it: 18 by 14 pixels, waving arms, red lamps for eyes.
const rgb = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
const toward = (hex, to, share) => 'rgb(' + rgb(hex).map(v => Math.round(v + (to - v) * share)).join() + ')';
const COLOUR = '#4fd8ff', LIGHT = toward(COLOUR, 255, .5), DARK = toward(COLOUR, 0, .42), SOCKET = toward(COLOUR, 0, .92);
export function paint(canvas, works) {
  const g = canvas.getContext('2d'), t = still ? 0 : performance.now(), wave = (at, ms) => Math.sin(at / ms), of = 10;
  const box = (x, y, w, h) => g.fillRect(Math.round((x + 1.5) * of), Math.round((y + 3) * of), Math.round(w * of), Math.round(h * of));
  const arms = works ? 80 : 320, lamps = works ? 70 : 260, shut = !works && !still && t % 3600 < 130;
  g.clearRect(0, 0, 220, 180);
  for (let y = 0; y < 14; y++) for (let x = 0; x < 18; x++) {
    if (!inBody(x, y)) continue;
    g.fillStyle = !inBody(x, y - 1) ? LIGHT : !inBody(x, y + 1) || (y > 1 && x > 9 && !inBody(x + 1, y)) ? DARK : COLOUR;
    box(x + (y > 7 ? Math.round(wave(t + (y * .8 + x) * arms, arms)) : 0), y, 1.04, 1.04);
  }
  EYES.forEach(([x, y], i) => {
    g.fillStyle = SOCKET; box(x - .3, y - .3, 2.6, 2.6);
    g.globalAlpha = shut ? .2 : .65 + .35 * wave(t + i * lamps * 1.3, lamps);
    g.fillStyle = '#ff5146'; box(x, y, 2, 2); g.globalAlpha = 1;
  });
}
