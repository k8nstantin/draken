// Tries the page of the app in a Chrome without a window, of the size of a phone, with real touches and a made-up Mac.
//
//   tools/phone/run.sh                     all parts side by side
//   node tools/phone/drive.mjs PART OUT    one part; its pictures go into the folder OUT
//
// It ends with 1 when something is not as it has to be.
import {spawn} from 'node:child_process';
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {createServer} from 'node:http';
import {tmpdir} from 'node:os';
import {join} from 'node:path';

const [part, out] = process.argv.slice(2);
// The page of the app, and for the part install the page that the QR code opens.
const ASSETS = new URL(part === 'install' ? '../../docs/phone/' : '../../android/app/src/main/assets/', import.meta.url);
const PAGE = part === 'install' ? 'index.html' : 'page.html';
const KINDS = {html: 'text/html', css: 'text/css', js: 'text/javascript', ttf: 'font/ttf'};
const CHROME = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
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
const text = what => js(`document.querySelector(${JSON.stringify(what)})?.innerText`);
const front = () => js(`(e=>e.querySelector('header b')?.innerText??e.querySelector('h1')?.innerText??'empty')(document.querySelector('.card.front'))`);
const calls = () => text('#calls');
const is = (what, found, wanted) => {
  const good = JSON.stringify(found) === JSON.stringify(wanted);
  if (!good) failed++;
  console.log(`${good ? 'ok  ' : 'FAIL'} ${what}${good ? '' : `: ${JSON.stringify(found)}, wanted ${JSON.stringify(wanted)}`}`);
};

// ---- the made-up Mac ----

const MINUTE = 60000, RUNS = 100 * MINUTE;
const split = (id, name, state, minutes, more = {}) => ({id, name, state, since_ms: RUNS - minutes * MINUTE, virtual: false, ...more});
const card = (id, said, last, ...parts) => ({id, name: parts[0].name, parts, said, last});
const CARDS = [
  card(1, 'The index gets 25 MB larger. Shall I keep it that way?', ['  edit src/search.rs    +48 -12', '  edit tests/search.rs  +31', '  22 passed, 0 failed'], split(1, 'search', 'asks', 14)),
  card(2, 'Which price should the customer see the next day?', ['  the basket is stored       good', '  the price is stored too    look'], split(2, 'shop', 'working', 3), split(9, 'review', 'asks', 9), split(10, 'server', 'working', 40)),
  card(3, 'May I delete docs/old_start.md?', ['  new docs/start.md  +94'], split(3, 'docs', 'asks', 4)),
  card(4, 'I stopped there. Nothing of March was written.', ['  January    8,214 orders', '  February   7,930 orders'], split(4, 'import', 'failed', 6)),
  card(5, 'Done. The smallest is 48 high now.', ['  edit app/buttons.kt  +20 -20', '  19 passed, 0 failed'], split(5, 'mobile', 'done', 11), split(11, 'screens', 'done', 11, {virtual: true})),
  card(6, 'I run them 200 times and write down what fails.', ['  run 20   all good', '  run 40   all good'], split(6, 'tests', 'working', 1)),
  card(8, '', ['$ cat today.md', '  - answer the agents', '$'], split(8, 'notes', 'quiet', 95)),
];
const PHRASE = 'What counts in war is to win, not to go on long.';
const news = (cards, all = CARDS.map(one => one.id)) => hear({drum: {now_ms: RUNS, phrase: PHRASE, all, cards}});
const isIn = async () => { await hear({stage: 'in'}); await news(CARDS); await wait(1700); };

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
    const own = ['page.html', 'page.css', 'page.js', 'fonts/Outfit.ttf', 'fonts/JetBrainsMono.ttf', 'favicon.ico'];
    is('it asked for its own files alone', asked.filter(file => !own.includes(file)), []);
  },
  async start() {
    await hear({stage: 'in'}); await news(CARDS); await wait(80); await shot('1'); await wait(200); await shot('2'); await wait(1600); await shot('3');
    is('it comes to rest on Draken', await front(), 'Draken');
    is('the line below', await calls(), '3 are looking for you');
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
    is('under the thumb nothing changes', [await front(), await calls()], ['mobile', '4 are looking for you']);
    await touch('touchEnd'); await wait(2600);
    is('then the new one is in front', await front(), 'tests'); await shot('new');
    await news([], [1, 2, 3, 4, 5, 8]); await wait(300);
    is('a terminal that closed is gone', [await front(), await calls()], ['Draken', '3 are looking for you']);
    await hear({stage: 'away'}); is('away', await calls(), 'Your Mac is away'); await shot('away');
    await hear({stage: 'in'}); await news(CARDS); is('and back', await calls(), '3 are looking for you');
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
    is('with a code it connects', await stands(code), `intent:${code}#Intent;scheme=draken;package=local.draken.phone;`);
    is('and offers Connect alone', [await js(`document.getElementById('install').hidden`), await text('#says')], [true, 'The drum of your Mac, on your phone']);
    is('without the app the phone comes back with ?get', (await js(`document.getElementById('connect').href`)).includes(encodeURIComponent(`?get#${code}`)), true);
    await shot('code');
    await js(`history.replaceState(null, '', '?get' + location.hash); dispatchEvent(new HashChangeEvent('hashchange'))`);
    is('then it offers Install too', [await js(`document.getElementById('install').hidden`), await js(`document.getElementById('connect').hidden`), await text('#says')], [false, false, 'Draken is not on this phone yet']);
    await shot('get');
    for (const wrong of [code.slice(1), code.replace('1:', '2:'), code + ';end', code.replace('my-mac', 'my%22mac'), '<b>']) is(`not with ${wrong.slice(0, 24)}`, await stands(wrong), '');
    is('no request holds the letters', asked.filter(file => !['index.html', 'install.css', 'install.js', 'favicon.ico'].includes(file)), []);
    is('Install leads to the newest release', await js(`document.getElementById('install').href`), 'https://github.com/k8nstantin/draken/releases/latest/download/draken-phone.apk');
  },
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
await send('Emulation.setDeviceMetricsOverride', {width: 393, height: 780, deviceScaleFactor: 2, mobile: true});
await send('Emulation.setTouchEmulationEnabled', {enabled: true});
await send('Page.addScriptToEvaluateOnNewDocument', {source: 'window.said = []; window.Phone = {say: word => { said.push(word); }};'});
await send('Page.navigate', {url: `http://127.0.0.1:${server.address().port}/${PAGE}`}); await wait(600);
await parts[part]();
is('no fault in the page', faults, []);
socket.close(); server.close(); chrome.kill();
await new Promise(done => chrome.once('exit', done));
rmSync(home, {recursive: true, force: true, maxRetries: 5, retryDelay: 100});
process.exit(failed ? 1 : 0);
