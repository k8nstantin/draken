// The made-up Mac of the trial: its terminals, their screens, and the news of them as Draken writes it.

export const MINUTE = 60000, RUNS = 100 * MINUTE;
const split = (id, name, state, minutes, more = {}) => ({id, name, state, since_ms: RUNS - minutes * MINUTE, virtual: false, what: 'agent', whole: false, ask: null, ...more});
const card = (id, said, last, ...parts) => ({id, name: parts[0].name, parts, said, last});
const ask = (text, choices, at = 1) => ({ask: {text, choices, at}});
export const SEARCH = 'The index gets 25 MB larger. Shall I keep it that way?', PRICE = 'Which price should the customer see the next day?';
export const CARDS = [
  card(1, SEARCH, ['\u23fa It works, but the index grows from 40 MB to 65 MB.', '  edit src/search.rs    +48 -12', '  edit tests/search.rs  +31', '  22 passed, 0 failed'], split(1, 'search', 'asks', 14, ask(SEARCH, ['Yes, keep it', 'No, make it smaller']))),
  card(2, PRICE, ['  the basket is stored       good', '  the price is stored too    look'], split(2, 'shop', 'working', 3), split(9, 'review', 'asks', 9, ask(PRICE, ['The new price', 'The old price', 'The new price, and say so'])), split(10, 'server', 'working', 40, {what: 'program'})),
  card(3, 'May I delete docs/old_start.md?', ['  new docs/start.md  +94'], split(3, 'docs', 'asks', 4, ask('May I delete docs/old_start.md?', ['Yes', 'No, leave it', 'Ask me later', 'Move it']))),
  card(4, 'I stopped there. Nothing of March was written.', ['  January    8,214 orders', '  February   7,930 orders'], split(4, 'import', 'failed', 6)),
  card(5, 'Done. The smallest is 48 high now.', ['  edit app/buttons.kt  +20 -20', '  19 passed, 0 failed'], split(5, 'mobile', 'done', 11), split(11, 'screens', 'done', 11, {virtual: true})),
  card(6, 'I run them 200 times and write down what fails.', ['  run 20   all good', '  run 40   all good'], split(6, 'tests', 'working', 1)),
  card(8, '', ['$ cat today.md', '  - answer the agents', '$'], split(8, 'notes', 'quiet', 95, {what: 'shell'})),
];
export const PHRASE = 'What counts in war is to win, not to go on long.';
export const IDS = CARDS.map(one => one.id);
export const drum = (cards = CARDS, all = IDS) => ({drum: {now_ms: RUNS, phrase: PHRASE, all, cards}});
// A card with one of its splits changed.
export const changed = (id, part, more) => { const one = CARDS.find(c => c.id === id); return {...one, parts: one.parts.map(p => p.id === part ? {...p, ...more} : p)}; };
export {card, split, ask};

const INK = 0x4fd8ff, WHITE = 0xe9ffee, GREEN = 0x35e07a, DIM = 0x4b8fa3;
const text = (t, i, more = {}) => ({t, ...(i === undefined ? {} : {i}), ...more});
// A screen of an agent that asks, as wide as the phone wants it.
export function screen(id, [columns, count] = [39, 24], more = {}) {
  const wide = columns, frame = line => [text('\u2502 ' + line.padEnd(wide - 4) + ' \u2502')];
  const rows = [
    [text('> ', WHITE, {s: 1}), text('make the search find words', WHITE, {s: 1})], [],
    [text('\u23fa', GREEN), text(' I read src/search.rs and its 22 tests.')], [],
    [text('\u23fa', GREEN), text(' '), text('Edit', WHITE, {s: 1}), text('(src/search.rs)')],
    [text('  '), text('\u23bf', DIM), text('  48 lines added, 12 taken out', DIM)],
    [text('    if word == asked {'.padEnd(wide), 0xffb3ac, {p: 0x3d1512})],
    [text('    if near(word, asked) <= 1 {'.padEnd(wide), 0xb8ffc9, {p: 0x06331a})],
    [text('\u5b57', undefined, {s: 16}), text(' is wide, and so is '), text('\u864e', undefined, {s: 16})], [],
    [text('\u256d' + '\u2500'.repeat(wide - 2) + '\u256e')],
    frame('The index gets 25 MB larger.'), frame('Shall I keep it that way?'), frame(''),
    [text('\u2502 '), text('\u276f', WHITE), text(' 1. Yes, keep it'.padEnd(wide - 5), WHITE, {s: 1}), text(' \u2502')],
    frame('  2. No, make it smaller'),
    [text('\u2570' + '\u2500'.repeat(wide - 2) + '\u256f')],
  ];
  while (rows.length < count) rows.push([]);
  return {screen: {id, columns, count, rows: rows.slice(0, count).map((row, at) => [at, row]), is_whole: true, cursor: [14, 2], back: 0, ink: INK, paper: 0, ...more}};
}
