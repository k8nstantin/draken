// Tries the page of the app in a Chrome without a window, of the size of a phone, with real touches and a made-up Mac.
//
//   tools/phone/run.sh                     all parts side by side
//   node tools/phone/drive.mjs PART OUT    one part; its pictures go into the folder OUT
//
// It ends with 1 when something is not as it has to be.
import {spawn} from 'node:child_process';
import {mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs';
import {createServer} from 'node:http';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {choiceOf} from '../../android/app/src/main/assets/means.js';
import {CARDS, PHRASE, RUNS, SEARCH, ask, card, changed, drum, screen, split} from './mac.mjs';

const [part, out] = process.argv.slice(2);
// The page of the app, and for the part install the page that the QR code opens.
const ASSETS = new URL(part === 'install' ? '../../docs/phone/' : '../../android/app/src/main/assets/', import.meta.url);
const PAGE = part === 'install' ? 'index.html' : 'page.html';
const KINDS = {html: 'text/html', css: 'text/css', js: 'text/javascript', ttf: 'font/ttf'};
const CHROME = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const WIDTH = 360, HEIGHT = 780; // the S24
const PERMIT = ['Yes', "Yes, and don't ask again for: cargo test", 'Yes, and switch to auto mode', 'No'];
const wait = ms => new Promise(done => setTimeout(done, ms));

const asked = [];
const server = createServer((question, answer) => {
  const file = question.url.slice(1);
  asked.push(file);
  try {
    const bytes = readFileSync(new URL(file, ASSETS));
    answer.writeHead(200, {'content-type': KINDS[file.split('.').pop()]}).end(bytes);
  } catch { answer.writeHead(404).end(); }
});
await new Promise(done => server.listen(0, '127.0.0.1', done));

const home = mkdtempSync(join(tmpdir(), 'draken-phone-'));
const chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + home, '--no-first-run', 'about:blank'], {stdio: ['ignore', 'ignore', 'pipe']});
const port = await new Promise((done, fail) => {
  let said = '';
  chrome.stderr.on('data', more => { const found = (said += more).match(/127\.0\.0\.1:(\d+)/); if (found) done(found[1]); });
  setTimeout(() => fail(new Error('Chrome did not start')), 15000).unref();
});
const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const socket = new WebSocket(pages.find(page => page.type === 'page').webSocketDebuggerUrl);
await new Promise(done => { socket.onopen = done; });

let count = 0, failed = 0;
const waiting = new Map(), faults = [];
socket.onmessage = message => {
  const {id, method, params, result, error} = JSON.parse(message.data);
  if (id) waiting.get(id)?.(result ?? error);
  if (method === 'Runtime.exceptionThrown') faults.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
  if (method === 'Log.entryAdded' && params.entry.level === 'error' && !params.entry.url?.endsWith('favicon.ico')) faults.push(params.entry.text);
};
const send = (method, params = {}) => new Promise(done => { waiting.set(++count, done); socket.send(JSON.stringify({id: count, method, params})); });
const js = async code => (await send('Runtime.evaluate', {expression: code, returnByValue: true})).result?.value;
const hear = says => js(`hear(${JSON.stringify(JSON.stringify(says))})`);
const shot = async name => writeFileSync(join(out, `${part}_${name}.png`), Buffer.from((await send('Page.captureScreenshot')).data, 'base64'));
const touch = (type, x, y) => send('Input.dispatchTouchEvent', {type, touchPoints: type === 'touchEnd' ? [] : [{x, y}]});
const drag = async (y, to, hold = 0) => {
  await touch('touchStart', 200, y);
  for (let i = 1; i <= 8; i++) { await touch('touchMove', 200, y + (to - y) * i / 8); await wait(16); }
  await wait(hold); await touch('touchEnd'); await wait(900);
};
const up = () => drag(500, 380), down = () => drag(380, 500);
const tap = async what => {
  const [x, y] = await js(`(r=>[r.x+r.width/2,r.y+r.height/2])(document.querySelector(${JSON.stringify(what)}).getBoundingClientRect())`);
  await touch('touchStart', x, y); await wait(40); await touch('touchEnd'); await wait(900);
};
const middle = what => js(`(r=>r&&[r.x+r.width/2,r.y+r.height/2])(document.querySelector(${JSON.stringify(what)})?.getBoundingClientRect())`);
// A finger that goes down in the middle of something, or beside it, and is let go after a while.
const hold = async (what, ms, [x, y] = [0, 0]) => { const [a, b] = await middle(what); await touch('touchStart', a + x, b + y); await wait(ms); await touch('touchEnd'); await wait(60); };
const told = () => js('told.splice(0)'), waits = () => js('waits');
const size = async (width, height) => { await send('Emulation.setDeviceMetricsOverride', {width, height, deviceScaleFactor: 2, mobile: true}); await wait(350); };
// Into a terminal by a tap on its card.
const into = async name => { for (let i = 0; i < 14 && await front() !== name; i++) await up(); await tap('.card.front header'); };
const keysNow = () => js(`[...document.querySelectorAll('#deck .key')].map(b => b.innerText.replace(/\\n/g, ' / '))`);
const heard = (words, done = true) => hear({heard: {text: words, done}});
const type = async words => { await tap('#write'); await send('Input.insertText', {text: words}); await wait(60); };
const text = what => js(`document.querySelector(${JSON.stringify(what)})?.innerText`);
const front = () => js(`(e=>e.querySelector('header b')?.innerText??e.querySelector('h1')?.innerText??'empty')(document.querySelector('.card.front'))`);
const calls = () => text('#calls');
const is = (what, found, wanted) => {
  const good = JSON.stringify(found) === JSON.stringify(wanted);
  if (!good) failed++;
  console.log(`${good ? 'ok  ' : 'FAIL'} ${what}${good ? '' : `: ${JSON.stringify(found)}, wanted ${JSON.stringify(wanted)}`}`);
};

const news = (cards, all) => hear(drum(cards, all));
const isIn = async () => { await hear({stage: 'in', hears: true}); await news(CARDS); await wait(1700); };

// Nothing to touch is smaller than a thumb, and nothing lies beyond the edge.
async function thumbs(...sizes) {
  const check = async name => { const small = await js(`[...document.querySelectorAll('button, .pick, #disc')].filter(b => b.offsetParent && getComputedStyle(b).visibility !== 'hidden' && !b.closest('[hidden], .card:not(.front), #drum[inert]')).map(b => [b, b.getBoundingClientRect()]).filter(([b, r]) => r.width && b.offsetWidth && (Math.min(b.offsetWidth, b.offsetHeight) < 52 || r.left < -1 && !b.closest('#map') || r.right > innerWidth + 1 && !b.closest('#map') || r.bottom > innerHeight + 1)).map(([b, r]) => (b.id || b.textContent) + ' ' + b.offsetWidth + ' x ' + b.offsetHeight)`); is(name, small, []); };
  for (const [width, height] of sizes) {
    const name = `${width}x${height}`, isWide = width > height; await size(width, height);
    await hear({stage: 'seek'}); await isIn(); await check(`${name}: Draken`); await shot(`${name}_draken`);
    await tap('#calls'); await wait(300); if (!isWide) { await check(`${name}: a card`); await shot(`${name}_card`); await tap('.card.front header'); } await hear(screen(1, [40, 24])); await wait(650);
    await check(`${name}: a question`); await shot(`${name}_asks`); await tap('#toggle'); await wait(300); await check(`${name}: the keys`); await tap('#toggle');
    if (!isWide) { await tap('#others'); await hear(screen(9, [40, 21])); await wait(650); await check(`${name}: three splits`); await tap('#back'); await into('mobile'); await wait(650); await check(`${name}: done`); await tap('#back'); }
    is(`${name}: nothing is wider`, await js('document.documentElement.scrollWidth <= innerWidth'), true);
  }
}

// A tablet: upright and in landscape the whole screen, with nothing cut and nothing on top of another.
async function tablets([short, long]) {
  const box = what => js(`(r=>[r.left,r.top,r.right,r.bottom].map(Math.round))(document.querySelector(${JSON.stringify(what)}).getBoundingClientRect())`);
  const fits = async (name, all) => {
    const [wide, high] = await js('[innerWidth, innerHeight]'), boxes = [];
    for (const one of all) boxes.push([one, await box(one)]);
    is(`${name}: nothing is cut`, boxes.filter(([, [l, t, r, b]]) => l < 0 || t < 0 || r > wide || b > high || r <= l || b <= t).map(([one]) => one), []);
    const apart = ([, [l, t, r, b]], [, [l2, t2, r2, b2]]) => r <= l2 || r2 <= l || b <= t2 || b2 <= t;
    const pairs = boxes.flatMap((one, i) => boxes.slice(i + 1).filter(other => !apart(one, other)).map(other => `${one[0]} on ${other[0]}`));
    is(`${name}: nothing is on another`, pairs, []);
  };
  await size(short, long); await isIn(); await shot('draken');
  is('the whole width is used', await js('document.querySelector("main").offsetWidth'), short);
  await fits('the drum', ['.card.front', '#calls', '#dtalk']);
  await tap('#calls'); await shot('asks'); is('the line leads on', await front(), 'search');
  const [left, , right] = await box('.card.front');
  is('a card is in the middle, and no wider than two thumbs reach', [Math.abs(left + right - short) <= 1, right - left <= 640], [true, true]);
  await told(); await tap('.card.front header'); const upright = (await told())[0].open;
  is('the terminal is as wide as the tablet', upright.id === 1 && upright.size[0] > short / 10, true);
  await hear(screen(1, upright.size, {cursor: [10, 2]})); await wait(700); await shot('terminal');
  const seen = () => js(`(p => Math.max(...[...p.querySelectorAll('.r>*')].map(r => r.getBoundingClientRect().right)) <= p.getBoundingClientRect().right)(document.querySelector('.page'))`);
  is('every column is seen', await seen(), true);
  await fits('the terminal', ['#top', '#pages', '#deck', '#write', '#talk', '#toggle']);
  await tap('#toggle'); await shot('disc'); await fits('the keys', ['#pages', '#disc', '#talk', '#toggle']); await tap('#toggle');
  await type('git log'); await wait(700); await shot('line'); await told(); await tap('#send'); await js('Phone.now()');
  is('a line goes to it', (await told()).some(one => one.answer?.id === 1 || one.type?.id === 1), true);
  await js('document.activeElement.blur()'); await told();
  await size(long, short); await wait(700); const across = (await told()).at(-1);
  is('turned over the same one is open, and wider', [await text('#name b'), (across.open ?? {size: across.size}).size[0] > upright.size[0]], ['search', true]);
  await hear(screen(1, (across.open ?? across).size, {cursor: [10, 2]})); await wait(400); await shot('across'); is('every column is seen across', await seen(), true);
  await fits('across', ['#drum', '#top', '#deck', '#write', '#talk', '#toggle']);
  await tap('#toggle'); await shot('across_disc'); await tap('#toggle');
  await size(short, long); await wait(500); await type('ls'); await size(long, short); await wait(500);
  const arranged = () => js(`[document.querySelector('main').classList.contains('wide'), document.activeElement.id === 'say']`);
  is('while words are typed nothing is arranged anew', await arranged(), [false, true]);
  await hear({keyboard: false}); await wait(700); is('without the keyboard it is, and the words stand there', [await arranged(), await js(`document.getElementById('say').value`)], [[true, false], 'ls']);
  await shot('across_words'); await tap('#drop');
  await js('document.getElementById("stage").focus()');
  while (await front() !== 'Draken') { await send('Input.dispatchKeyEvent', {type: 'keyDown', key: 'ArrowUp'}); await wait(700); }
  await wait(600); await shot('across_draken'); await fits('across, Draken', ['#drum', '#home canvas', '#home .made']);
}

const parts = {
  async before() {
    for (const stage of ['seek', 'scan', 'finger', 'locked', 'lost', 'used', 'strange', 'old', 'no_finger', 'no_camera']) {
      await hear({stage}); await wait(120); await shot(stage);
    }
    is('what it said by itself', await js('said'), ['ready']);
    await hear({stage: 'ask', mac: 'my-mac.local', replaces: true}); await wait(120); await shot('ask');
    is('a link asks by name', await text('#before h1'), 'Connect to my-mac.local?');
    await tap('#again'); await tap('#scan');
    is('and is answered', await js('said.splice(1)'), ['connect', 'leave']);
    await hear({stage: 'lost'}); await tap('#again'); await tap('#scan');
    is('its two buttons', await js('said'), ['ready', 'again', 'scan']);
    await hear({stage: 'scan'});
    is('the camera is seen through the page', await js(`getComputedStyle(document.body).backgroundColor`), 'rgba(0, 0, 0, 0)');
    const own = [...readdirSync(ASSETS), 'fonts/Outfit.ttf', 'fonts/JetBrainsMono.ttf', 'favicon.ico'];
    is('it asked for its own files alone', asked.filter(file => !own.includes(file)), []);
  },
  async start() {
    await hear({stage: 'in'}); await news(CARDS); await wait(80); await shot('1'); await wait(200); await shot('2'); await wait(1600); await shot('3');
    is('it comes to rest on Draken', await front(), 'Draken');
    is('the line below', await calls(), '3 need you');
    is('the counts', (await text('.tallies')).replace(/\s+/g, ' '), '3 need you 3 working 3 stopped');
    is('the phrase of the Mac', await text('.phrase'), `\u201c${PHRASE}\u201d`);
    await down(); is('an empty place is behind it', await front(), 'empty'); await shot('4');
  },
  async drum() {
    await isIn();
    const order = [];
    for (let i = 0; i < 7; i++) { await up(); order.push(await front()); if (i < 5) await shot(order.at(-1)); }
    is('those that ask first, then red, green, grey', order, ['search', 'shop', 'docs', 'import', 'mobile', 'tests', 'notes']);
    is('a split that asks is named', await js(`document.querySelector('.card[data-id="2"] .state').textContent`), 'review needs you, 9 min');
    await tap('#calls'); is('the line leads to the one that waits longest', await front(), 'search');
    await drag(500, 430, 200); is('a slow short push turns by one', await front(), 'shop');
    await down(); await down(); is('back to the front', await front(), 'Draken');
    await tap('.tally.red'); is('a count leads to its colour', await front(), 'import');
    is('nothing is wider than the phone', await js('document.documentElement.scrollWidth <= innerWidth'), true);
  },
  async late() {
    await isIn(); await up(); await up(); await up(); await up(); await up();
    is('it stands on a green one', await front(), 'mobile');
    await touch('touchStart', 200, 400); await touch('touchMove', 200, 385);
    await news([card(6, 'Wait for the database?', ['  200 runs'], split(6, 'tests', 'asks', 20))]); await wait(1800);
    is('under the thumb nothing changes', [await front(), await calls()], ['mobile', '4 need you']);
    await touch('touchEnd'); await wait(2600);
    is('then the new one is in front', await front(), 'tests'); await shot('new');
    await news([], [1, 2, 3, 4, 5, 8]); await wait(300);
    is('a terminal that closed is gone', [await front(), await calls()], ['Draken', '3 need you']);
    await hear({stage: 'away'}); is('away', await calls(), 'Mac away'); await shot('away');
    await hear({stage: 'in'}); await news(CARDS); is('and back', await calls(), '3 need you');
    await hear({stage: 'finger'});
    is('while the finger is awaited nothing of a terminal is there', await js(`[...document.querySelectorAll('.card')].filter(one => one.dataset.id > 0).length`), 0);
  },
  async markup() {
    const evil = '<img src=x onerror="document.title=1"><b>bold</b>';
    await hear({stage: 'in'});
    await news([card(1, evil, [evil], split(1, evil, 'asks', 1), split(2, evil, 'done', 1))], [1]); await wait(1700); await up(); await shot('text');
    is('markup stands there as text', [await text('.card.front .ask'), await js(`document.querySelectorAll('.card img, .card .ask b').length`), await js('document.title')], [evil, 0, 'Draken']);
  },
  async install() {
    const code = `1:192.168.1.20:47365:my-mac.local:${'A'.repeat(43)}:${'B'.repeat(22)}`;
    is('without a code it installs alone', [await js(`document.getElementById('connect').hidden`), await text('#says')], [true, 'On your Mac: right click, Control remotely. Then scan the code there.']);
    await shot('alone');
    const stands = async letters => { await js(`location.hash = ${JSON.stringify(letters)}`); await wait(200); return js(`document.getElementById('connect').hidden ? '' : document.getElementById('connect').href.split('S.browser')[0]`); };
    is('with a code it connects', await stands(code), `intent:${code}#Intent;scheme=draken3;package=local.draken.phone;`);
    is('and offers Connect alone', [await js(`document.getElementById('install').hidden`), await text('#says')], [true, 'The drum of your Mac, on your phone']);
    is('without the app the phone comes back with ?get', (await js(`document.getElementById('connect').href`)).includes(encodeURIComponent(`?get#${code}`)), true);
    await shot('code');
    await js(`history.replaceState(null, '', '?get' + location.hash); dispatchEvent(new HashChangeEvent('hashchange'))`);
    is('then it offers Install too', [await js(`document.getElementById('install').hidden`), await js(`document.getElementById('connect').hidden`), await text('#says')], [false, false, 'Install the newest Draken, then tap Connect']);
    await shot('get');
    for (const wrong of [code.slice(1), code.replace('1:', '2:'), code + ';end', code.replace('my-mac', 'my%22mac'), '<b>']) is(`not with ${wrong.slice(0, 24)}`, await stands(wrong), '');
    is('no request holds the letters', asked.filter(file => !['index.html', 'install.css', 'install.js', 'favicon.ico'].includes(file)), []);
    is('Install leads to the newest release', await js(`document.getElementById('install').href`), 'https://github.com/k8nstantin/draken/releases/latest/download/draken-phone.apk');
  },
  // Into a terminal and back: what the Mac is told, and what of its screen is seen.
  async terminal() {
    await isIn(); await told(); await tap('#calls'); await tap('.card.front header');
    const [open] = await told();
    is('the Mac is told which one is open, and its size', open, {open: {id: 1, size: [40, 24]}});
    await hear(screen(1, open.open.size)); await wait(100); await shot('asks');
    is('above it stands how it stands', [await text('#name b'), await text('#name small')], ['search', 'Needs you, 14 min']);
    is('a row is as wide as the page', await js(`(r => Math.round(r.scrollWidth - r.clientWidth))(document.querySelector('.page .r'))`), 0);
    is('the frame closes: every row ends at the same place', await js(`new Set([...document.querySelectorAll('.page .r')].slice(10, 17).map(r => Math.round([...r.children].reduce((w, s) => w + s.getBoundingClientRect().width, 0) * 4) / 4)).size`), 1);
    is('nothing below the last row that says something', await js(`[...document.querySelectorAll('.page .r')].filter(r => !r.hidden).length`), 17);
    is('it stands where it was asked, all of it above the keys', await js(`(p => p.scrollHeight - p.clientHeight)(document.querySelector('.page'))`), 0);
    await hear({screen: {...screen(1).screen, columns: 40, count: 24, is_whole: false, rows: [[0, [{t: 'another first row'}]]]}});
    is('a row that changed is another one', await js(`document.querySelector('.page .r').textContent`), 'another first row');
    is('and the others stay', await js(`document.querySelectorAll('.page .r')[2].textContent`), '\u25cf I read src/search.rs and its 22 tests.');
    is('the others that need the operator', await text('#others'), '2'); await tap('#others');
    is('lead to the next one, at the split that asks', [await text('#name b'), (await told()).at(-1).open.id], ['review', 9]);
    await hear(screen(9, [40, 21])); await shot('splits');
    await tap('#map button:last-child'); is('a tab leads to its split', [await text('#name b'), (await told()).at(-1).open.id], ['server', 10]);
    await hear(screen(10, [40, 21]));
    await drag(300, 420); is('a finger moves it as the wheel does', (await told()).reduce((sum, one) => sum + (one.scroll?.rows ?? 0), 0) >= 6, true);
    await hear({screen: {...screen(10).screen, back: 40}}); await wait(80); is('far up there is a way to the newest line', await js(`$ = document.getElementById('newest').hidden`), false);
    await shot('up'); await tap('#newest'); is('that leads there', (await told()).at(-1), {scroll: {id: 10, rows: -40}});
    await news([], [1, 3, 4, 5, 6, 8]); await wait(300);
    is('one that closes leads to the drum', [(await told()).at(-1), await js(`document.getElementById('terminal').classList.contains('away')`)], ['leave', true]);
    await news(); await wait(1500); await into('notes'); await type('only for this one'); await js(`document.activeElement.blur()`);
    await hear({drum: {now_ms: 1000, phrase: PHRASE, all: [8, 21], cards: [card(8, '', ['$'], split(8, 'other', 'quiet', 0, {what: 'shell'})), card(21, '', ['$'], split(21, 'more', 'quiet', 0, {what: 'shell'}))]}}); await wait(300);
    is('Draken started anew: the drum is there', await js(`document.getElementById('terminal').classList.contains('away')`), true); await into('other');
    is('and no words go over to another terminal', await js(`document.getElementById('say').value`), '');
    await hear({drum: {now_ms: 900, phrase: PHRASE, all: [21], cards: []}}); await wait(300); is('and one that is gone leads to the drum', await js(`document.getElementById('terminal').classList.contains('away')`), true);
    is('the app hears when the way back leads to the drum', (await js('said')).slice(1), ['inside', 'outside', 'inside', 'outside', 'inside', 'outside']);
  },
  async answers() {
    await isIn(); await told(); await tap('#calls');
    is('a mark that Android has only as a coloured picture is another one', await js(`document.querySelector('.card.front .l').textContent.slice(0, 10)`), '\u25cf It works');
    is('a card has its choices', await js(`[...document.querySelectorAll('.card.front .pick')].map(b => b.textContent)`), ['Yes, keep it', 'No, make it smaller']);
    await tap('.card.front .pick:last-child'); await shot('answered');
    const answer = {answer: {id: 1, asked: {text: SEARCH, choices: ['Yes, keep it', 'No, make it smaller']}, with: {choice: 2}}};
    is('it waits with the app', [await waits(), await told()], [[answer], []]);
    is('the count goes down', await js(`document.querySelector('.tallies .yellow, .tally.yellow').innerText.trim().split(/\\s+/)[0]`), '2');
    await wait(900); is('and the drum goes on to the next one', await front(), 'shop');
    await tap('#undo'); is('Undo takes it back', [await waits(), await told(), await front()], [[], [], 'search']);
    is('and it asks as before', await js(`document.querySelector('.card.front .state').textContent`), 'Needs you, 14 min');
    await tap('.card.front .pick:first-child'); await wait(3600); is('after four seconds there is no way back', await js(`document.getElementById('undo').hidden`), true);
    await js('Phone.now()'); await told(); await hear({said: {not_answered: 1}}); await wait(100);
    is('an answer that was not given is said, and the card asks again', [await text('#dline'), await calls()], ['Not answered: open it', '3 need you']);
    await tap('#calls'); await tap('.card.front header'); await told(); await tap('#deck .key'); await tap('#deck .undo');
    is('the same in the open terminal', [await waits(), await keysNow()], [[], ['Yes, keep it', 'No, make it smaller']]);
    const [x, y] = await middle('#deck .key'); await wait(600);
    for (let i = 0; i < 2; i++) { await touch('touchStart', x, y); await wait(30); await touch('touchEnd'); await wait(120); }
    is('two taps are one answer', [(await waits()).length, await keysNow()], [1, ['Undo / Yes, keep it', 'Next / shop needs you']]);
    await tap('#back'); is('on the way out it goes to the Mac', (await told()).map(one => Object.keys(one)[0]).filter(one => one !== '0'), ['answer']);
    for (let i = 0; i < 9 && await front() !== 'docs'; i++) await up(); is('more than three choices are answered in the terminal', [await front(), await js(`document.querySelectorAll('.card.front .pick').length`)], ['docs', 0]);
  },
  // What is meant by words at a question: one choice, some that could be meant, or words of the operator's own.
  async means() {
    const other = ['The new price', 'The old price', 'The new price, and say so'], two = ['Yes, keep it', 'No, make it smaller'], tool = ['Allow once', 'Allow always', 'Reject (esc)'];
    const all = (name, choices, table) => is(name, table.map(([words]) => [words, choiceOf(words, choices)]), table);
    const one = at => ({one: at}), either = (...some) => ({either: some});
    all('what was said on 2027-01-02', PERMIT, [['yes and proceed in auto mode', one(2)], ['yes', one(0)], ['three', one(2)]]);
    all('the exact words', PERMIT, [['Yes.', one(0)], ['no', one(3)], ['yes and switch to auto mode', one(2)]]);
    all('the number', PERMIT, [['number three', one(2)], ['Option 3', one(2)], ['the third one', one(2)], ['4', one(3)], ['number to', one(1)], ['to', either(1)], ['nine', either(0, 1, 2, 3)], ['12', either(0, 1, 2, 3)]]);
    all('own words that clearly mean one', PERMIT, [['yes go ahead', one(0)], ['okay', one(0)], ['auto mode', one(2)], ['Yes, and change to auto-mode please', one(2)], ["yes don't ask again", one(1)]]);
    all('two that could be meant', PERMIT, [['yes but ask again', either(0, 1, 2)], ['yes and', either(0, 1, 2)], ['yes run the tests', either(0, 1, 2)]]);
    all('words of their own', PERMIT, [['', null], ['the', null], ['what does it do', null], ['no use grep instead', null], ['switch to auto mode after you fix the tests', null], ['next', null]]);
    all('other questions', other, [['the new price', one(0)], ['new price', one(0)], ['the old', one(1)], ['say so', one(2)], ['yes', null], ['no', null], ['both', null]]);
    all('of two', two, [['yes', one(0)], ['no', one(1)], ['make it smaller', one(1)], ['keep it under 40 MB', null], ['no, only index the titles', null]]);
    all('with other words for yes and no', tool, [['allow once', one(0)], ['always', one(1)], ['yes', either(0, 1)], ['no', one(2)], ['reject', one(2)]]);
    const noes = ['no', 'No.', 'nope', "don't", 'do not', 'stop', 'never', 'cancel', "don't ask again", 'never ask again', 'no auto mode', 'do not switch to auto mode', 'no 1', 'no 2', 'no 3', "don't proceed", 'stop, no, yes', 'no, allow always'];
    const isYes = text => /^(yes|allow)/i.test(text);
    is('no and its like take no yes', [PERMIT, two, tool, ['Yes', 'Yes, always'], ['Yes', 'Later']].flatMap(choices => noes.filter(words => isYes(choices[choiceOf(words, choices)?.one] ?? ''))), []);
  },
  // A question with four choices: its rows are touched, and what could mean two of them leads to their keys.
  async question() {
    const TEXT = 'Do you want to proceed?', lines = [[3, 3], [4, 5], [6, 6], [7, 7]], answer = n => [{answer: {id: 1, asked: {text: TEXT, choices: PERMIT}, with: {choice: n}}}];
    const rows = ['  cargo test --all', '', TEXT, '\u276f 1. Yes', "  2. Yes, and don't ask again for:", '     cargo test', '  3. Yes, and switch to auto mode', '  4. No', '', 'Esc to cancel'];
    const shows = (some, more = {}) => hear({screen: {id: 1, columns: 40, count: 24, is_whole: true, cursor: null, back: 0, ink: 0x4fd8ff, paper: 0, rows: Array.from({length: 24}, (_, at) => [at, some[at] ? [{t: some[at]}] : []]), ...more}});
    await isIn(); await news([card(1, TEXT, ['  cargo test --all'], split(1, 'search', 'asks', 14, {ask: {text: TEXT, choices: PERMIT, at: 1, lines}}))]); await wait(300);
    await into('search'); await shows(rows); await wait(700); await told();
    const row = async at => { const [x, y] = await js(`(r => [r.x + 60, r.y + r.height / 2])(document.querySelectorAll('.page .r')[${at}].getBoundingClientRect())`); await touch('touchStart', x, y); await wait(40); await touch('touchEnd'); await wait(200); };
    const back = async () => { await wait(600); await tap('#deck .undo'); await wait(700); }, line = () => js(`document.getElementById('say').value`);
    await shot('asks'); is('its choices are keys', await keysNow(), PERMIT);
    for (const at of [0, 2, 9]) await row(at); is('a touch beside the choices does nothing', await waits(), []);
    for (const [at, n] of [[3, 1], [4, 2], [5, 2], [6, 3], [7, 4]]) { await row(at); is(`a touch on row ${at} takes choice ${n}`, await waits(), answer(n)); if (at === 6) await shot('touched'); await back(); is('and Undo takes it back', [await waits(), await keysNow()], [[], PERMIT]); }
    await shows(['one row more', ...rows]); await row(6); is('a screen that is newer than the card: the row shows another number', await waits(), []); await shows(rows);
    await shows(['', '', ...rows], {back: 2}); await wait(100); await row(8); is('scrolled back it is the same row', await waits(), answer(3)); await back(); await shows(rows);
    const [x, y] = await middle('#talk'), says = async words => { await wait(650); await touch('touchStart', x, y); await wait(500); await touch('touchEnd'); await wait(60); await heard(words); await wait(750); };
    await says('yes and proceed in auto mode'); is('what was said that day', await waits(), answer(3)); await shot('said'); await back();
    await says('yes'); is('yes', await waits(), answer(1)); await back();
    await says("don't ask again"); is('two that could be meant: nothing is sent', [await waits(), await told().then(all => all.filter(one => one.type || one.answer))], [[], []]);
    is('they are the keys, and the words stand below', [await keysNow(), await line(), await text('#note')], [[PERMIT[1], PERMIT[3], 'All choices'], "Don't ask again", 'Which one do you mean?']); await shot('which');
    await tap('#deck .key:nth-child(3)'); is('All choices', await keysNow(), PERMIT); await wait(600); await shot('all');
    await tap('#deck .key:nth-child(2)'); is('a key answers, and the words are gone', [await waits(), await line()], [answer(2), '']); await back();
    await says("don't ask again"); await tap('#send'); is('Send gives the words as they are', (await waits())[0]?.answer.with, {words: "Don't ask again"}); await back(); await tap('#drop'); await wait(700);
    await says('number nine'); is('a number that no choice has', [await waits(), await line(), await keysNow(), await text('#note')], [[], '', PERMIT, 'Which one do you mean?']);
    await type('3'); await js(`document.activeElement.blur()`); await wait(650); await tap('#send'); is('typed it is the same', await waits(), answer(3)); await back();
    await says('no'); is('no', await waits(), answer(4)); await js('Phone.now()'); await told();
    await news([changed(1, 1, {state: 'working', ask: null, since_ms: RUNS})]); await wait(4200); await row(3); is('when the question is gone a touch does nothing', [await waits(), (await keysNow())[0]], [[], 'Stop / hold']);
  },
  async typing() {
    await isIn(); await into('notes'); await told();
    is('the keys at a shell', await keysNow(), ['git status', 'git diff', 'git log', 'Next / search needs you']);
    await tap('#deck .key'); is('a command for a shell waits for Run', [await js(`document.getElementById('say').value`), await text('#send'), await told()], ['git status', 'Run\nto notes', []]);
    await shot('command'); await tap('#send'); is('and then goes at once', await told(), [{type: {id: 8, text: 'git status'}}]);
    await type('make'); await shot('typed'); await send('Input.dispatchKeyEvent', {type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r'}); await wait(100);
    is('the return key sends', [await told(), await js(`document.getElementById('say').value`)], [[{type: {id: 8, text: 'make'}}], '']);
    await js(`document.activeElement.blur()`); await wait(100); is('the last lines are keys', (await keysNow()).length, 4);
    await tap('#back'); await into('search'); await told(); await type('keep it under 40 MB');
    await js(`document.activeElement.blur()`); await wait(100); is('Send says what it does', await text('#send .t'), 'Send\nas your answer'); await tap('#back'); await into('search');
    is('unsent words are there again', await js(`document.getElementById('say').value`), 'keep it under 40 MB');
    await tap('#drop'); is('thrown away', await js(`document.getElementById('say').value`), ''); await wait(600); await tap('#drop'); is('and brought back', await js(`document.getElementById('say').value`), 'keep it under 40 MB');
    await wait(600); await tap('#send'); const [answer] = await waits();
    is('words in place of a choice', answer.answer.with, {words: 'keep it under 40 MB'}); await shot('sent');
    await js('Phone.now()'); await hear({said: {not_sent: 1}}); await wait(100);
    is('what was not sent stands there again', [await js(`document.getElementById('say').value`), await text('#note')], ['keep it under 40 MB', 'Not sent: look at the question']);
    await hear({stage: 'away'}); await told(); await wait(700); await tap('#send'); await shot('away');
    is('with the Mac away it waits', [await text('#send .t'), await told(), await js(`document.getElementById('say').value`)], ['It waits\nyour Mac is away', [], 'keep it under 40 MB']);
    await hear({stage: 'in'}); await news(); is('and back again it is open there', (await told())[0]?.open?.id, 1);
    await tap('#drop'); await hear({unsent: {type: {id: 1, text: 'only the titles'}}}); await wait(100);
    is('what could not go stands there again', [await js(`document.getElementById('say').value`), await text('#note')], ['only the titles', 'Not sent: your Mac is away']);
  },
  async disc() {
    await isIn(); await into('notes'); await told(); await tap('#toggle'); await shot('disc');
    const keys = async () => (await told()).map(one => one.key.key);
    for (const [name, at] of [['up', [0, -80]], ['down', [0, 80]], ['left', [-80, 0]], ['right', [80, 0]], ['enter', [0, 0]]]) { await hold('#disc', 40, at); is(`the disc: ${name}`, await keys(), [name]); }
    await hold('#disc', 1000, [0, 80]); const many = await keys(); is('held, it goes on', [many.length > 3, new Set(many).size], [true, 1]); await wait(300); is('and stops when it is let go', await keys(), []);
    const [x, y] = await middle('#disc'), at = degrees => [x + 80 * Math.cos(degrees * Math.PI / 180), y + 80 * Math.sin(degrees * Math.PI / 180)];
    await touch('touchStart', ...at(0)); for (let d = 5; d <= 135; d += 5) { await touch('touchMove', ...at(d)); await wait(5); }
    is('turned by 135 degrees it gives four down', (await keys()).slice(1), ['down', 'down', 'down', 'down']);
    for (let d = 130; d >= -5; d -= 5) { await touch('touchMove', ...at(d)); await wait(5); } await touch('touchEnd');
    is('and back four up', await keys(), ['up', 'up', 'up', 'up']);
    for (const [name, wanted] of [['Esc', 'esc'], ['Space', 'space'], ['Tab', 'tab']]) { await tap(`[data-key=${name}]`); is(name, await keys(), [wanted]); }
    await hold('[data-key=Tab]', 500); is('Tab held', await keys(), ['shift_tab']);
    await hold('#keys .halt', 200); is('Stop touched does nothing', await keys(), []);
    await hold('#keys .halt', 700); is('held, it is Ctrl C', await keys(), ['interrupt']);
    await tap('#toggle'); await tap('#back'); await into('tests'); await told();
    is('an agent at work', await keysNow(), ['Stop / hold', 'Next / search needs you']); await shot('works');
    await hold('#deck .halt', 200); is('is not stopped by a touch', await told(), []);
    await hold('#deck .halt', 700); is('but when it is held, by Esc', await told(), [{key: {id: 6, key: 'esc'}}]);
    is('and stands so', [await text('#name small'), (await keysNow())[0]], ['Stopped, just now', 'Go on']);
  },
  // The phone writes down what it hears; here the words are made up.
  async talk() {
    await isIn(); await js('said.splice(0)'); await into('mobile'); await told(); const says = () => js(`said.splice(0).filter(one => !/side/.test(one))`), line = () => js(`document.getElementById('say').value`);
    const [x, y] = await middle('#talk'), press = async ms => { await touch('touchStart', x, y); await wait(ms); await touch('touchEnd'); await wait(60); };
    await press(700); is('held it hears until it is let go', await says(), ['listen', 'hush']);
    await heard('run the tests again', false); await shot('hears'); await heard('run the tests again and tell me what fails');
    is('the words stand there, and nothing is sent', [await line(), await waits(), await text('#send .t')], ['Run the tests again and tell me what fails', [], 'Send\nto mobile']); await shot('heard');
    await wait(650); await tap('#more'); await heard('and commit'); is('one hears more and puts it behind them', [await says(), await line()], [['listen free'], 'Run the tests again and tell me what fails and commit']);
    await wait(650); await tap('#send'); is('Send sends them', await waits(), [{type: {id: 5, text: 'Run the tests again and tell me what fails and commit'}}]);
    await js('Phone.now()'); await told(); await tap('#back'); await into('mobile'); await wait(300); await js(`S = 0`);
    await news([changed(5, 5, {since_ms: 0})]); await wait(700); await says();
    await press(100); await wait(700); await press(60); is('touched, it hears with free hands until the next touch', await says(), ['listen', 'free', 'hush']);
    await heard('show me what changed'); await wait(100); await shot('key');
    is('the words of a key are that key', [await js(`document.querySelector('#deck .said')?.textContent`), await waits()], ['Show me what changed', []]);
    await wait(600); is('and it is done', await waits(), [{type: {id: 5, text: 'Show me what changed'}}]);
    await wait(700); await press(500); await heard(''); is('nothing heard', await text('#note'), 'I heard nothing. Hold, speak, let go.'); await shot('nothing');
    await press(500); await heard('Back to the drum.'); await wait(700); is('back to the drum', await js(`document.getElementById('terminal').classList.contains('away')`), true);
    await into('notes'); await told(); await press(500); await heard('git log'); await wait(700); is('at a shell a key is not pressed by a word', [await line(), await told()], ['git log', []]);
    await wait(100); await tap('#drop'); await wait(700); await press(500); await heard('Open build'); await wait(700); is('a name that nobody has is words', await line(), 'Open build');
    await tap('#drop'); await wait(700); await press(500); await heard('open review'); await wait(700); is('a split by its name', await text('#name b'), 'review');
    await hear({hears: false}); await wait(100); await shot('mute'); is('a phone that cannot: the keyboard has its place', [await js(`getComputedStyle(document.getElementById('talk')).display`), await js(`document.getElementById('write').offsetHeight`)], ['none', 74]);
  },
  async drumtalk() {
    await isIn(); await tap('#calls'); await js('said.splice(0)'); const [x, y] = await middle('#dtalk'), press = async (ms = 500) => { await touch('touchStart', x, y); await wait(ms); await touch('touchEnd'); await wait(60); };
    await press(); await heard('no only index', false); await shot('hears'); await heard('no, only index the titles'); await shot('heard');
    is('words for the agent on the card', [await js('said.splice(0)'), await text('#dline'), await text('#dsend .t')], [['listen', 'hush'], 'No, only index the titles', 'Send\nto search, as answer']);
    await up(); is('they stay with it when the drum turns', await text('#dsend .t'), 'Send\nto search, as answer');
    await tap('#dsend'); is('and go there', (await waits())[0].answer.with, {words: 'No, only index the titles'}); await js('Phone.now()');
    await news([changed(1, 1, {state: 'working', since_ms: RUNS, ask: null})]); await tap('#calls'); await wait(700); is('on to the next', await front(), 'shop'); await press(); await heard('the old'); await wait(700);
    is('the beginning of one choice answers', (await waits())[0]?.answer.with, {choice: 2}); await wait(4200);
    await press(); await heard('next'); await wait(1500); is('next', await front(), 'docs');
    await press(); await heard('new terminal'); await wait(700); is('new terminal', (await told()).at(-1), {new: [40, 24]});
    await hear({said: {new: 12}}); await news([card(12, '', [], split(12, 'terminal 12', 'quiet', 0, {what: 'shell'}))], [1, 2, 3, 4, 5, 6, 8, 12]); await wait(500);
    is('it is open when it is there', [await text('#name b'), (await told()).at(-1).open?.id], ['terminal 12', 12]);
    await tap('#back'); await hear(drum()); await tap('#calls'); await wait(700); while (await front() !== 'search') await down(); await press(); await heard('yes index the titles'); await wait(1300);
    is('what could mean two leads to their keys in the terminal', [await text('#name b'), await keysNow(), await js(`document.getElementById('say').value`)], ['search', ['Yes, keep it', 'All choices'], 'yes index the titles']); await tap('#drop');
    await tap('#back'); await press(); await heard('open tests'); await wait(1200); is('open tests', await text('#name b'), 'tests');
  },
  // Held across: the drum as a wheel, and what is in front of it beside it.
  async landscape() {
    await size(780, 360); await isIn(); await shot('draken'); await told();
    is('the Draken screen stands there large', await js(`document.getElementById('home').offsetWidth`), 628);
    const spin = async (from, to) => { await touch('touchStart', 76, from); for (let i = 1; i <= 8; i++) { await touch('touchMove', 76, from + (to - from) * i / 8); await wait(16); } await wait(150); await touch('touchEnd'); };
    await spin(220, 130); is('nothing opens while it turns', await told(), []); await wait(1100);
    is('the terminal in front opens when it rests', [(await told())[0], await text('#map') === ''], [{open: {id: 1, size: [68, 12]}}, true]);
    await hear(screen(1, [68, 12], {cursor: [10, 2]})); await wait(100); await shot('asks');
    await spin(220, 130); await wait(1100); is('and the next one', (await told()).at(-1).open.id, 9); await hear(screen(9, [68, 12])); await shot('splits');
    await news([card(6, 'Wait?', [], split(6, 'tests', 'asks', 20, ask('Wait?', ['Yes', 'No'])))]); await wait(1800); is('a new one that asks turns nothing', await text('#map .on'), 'review');
    await tap('#calls'); await wait(900); is('the line leads to the first', await text('#name b'), 'tests');
    await tap('#toggle'); await shot('disc'); await tap('#toggle');
    await size(WIDTH, HEIGHT); await wait(500); is('turned over the same one is open', [await text('#name b'), await js(`document.getElementById('terminal').classList.contains('away')`)], ['tests', false]);
    is('and has the size of upright', (await told()).at(-1).open, {id: 6, size: [40, 24]}); await shot('upright');
  },
  async tablet() { await tablets([800, 1280]); },
  async tablet_small() { await tablets([600, 960]); },
  async thumb() { await thumbs([360, 780], [780, 360]); },
  async thumb_large() { await thumbs([393, 852], [852, 393]); },
  async thumb_low() { await thumbs([360, 640], [640, 360]); },
  async sizes() {
    for (const [width, height] of [[360, 600], [412, 915], [900, 412]]) {
      await send('Emulation.setDeviceMetricsOverride', {width, height, deviceScaleFactor: 2, mobile: true}); await wait(200);
      await hear({stage: 'seek'}); await isIn();
      is(`${width} by ${height}: nothing is wider`, await js('document.documentElement.scrollWidth <= innerWidth'), true);
      await shot(`${width}_draken`); await tap('#calls'); await shot(`${width}_search`);
      is(`${width} by ${height}: the line leads on`, await front(), 'search');
      await hear({stage: 'lost'}); await shot(`${width}_lost`);
    }
  },
};

await send('Runtime.enable'); await send('Page.enable'); await send('Log.enable');
await send('Emulation.setDeviceMetricsOverride', {width: WIDTH, height: HEIGHT, deviceScaleFactor: 2, mobile: true});
await send('Emulation.setTouchEmulationEnabled', {enabled: true});
await send('Page.addScriptToEvaluateOnNewDocument', {source: 'window.said = []; window.told = []; window.waits = []; window.Phone = {say: word => { said.push(word); }, tell: json => { told.push(JSON.parse(json)); }, later: json => { Phone.now(); waits = [JSON.parse(json)]; }, now: () => { told.push(...waits); waits = []; }, back: () => { const had = waits.length > 0; waits = []; return had; }};'});
await send('Page.navigate', {url: `http://127.0.0.1:${server.address().port}/${PAGE}`}); await wait(600);
await parts[part]();
is('no fault in the page', faults, []);
socket.close(); server.close(); chrome.kill();
await new Promise(done => chrome.once('exit', done));
rmSync(home, {recursive: true, force: true, maxRetries: 5, retryDelay: 100});
process.exit(failed ? 1 : 0);
