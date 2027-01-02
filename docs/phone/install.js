// The page that the QR code of Draken opens. What stands after the # says where the Mac is, and holds the code that is
// good once. A browser does not send it, and this page does not either: it only hands it to the app.
'use strict';
{
// The number of the newest app. The build of the app reads it here, and each one that is given out has a higher one.
const APP = 3;
const $ = id => document.getElementById(id);
// 1:ADDRESS:PORT:NAME.local:SHA256:CODE, as src/phone/code.rs writes it.
const LETTERS = /^1:[0-9.]{7,15}:[0-9]{1,5}:[A-Za-z0-9-]{1,63}\.local:[A-Za-z0-9_-]{43}:[A-Za-z0-9_-]{22}$/;

function stand() {
  const letters = location.hash.slice(1), isGood = LETTERS.test(letters);
  // The phone has no app of this number: its browser came back here from Connect.
  const isMissing = isGood && new URLSearchParams(location.search).has('get');
  $('connect').hidden = !isGood;
  $('install').hidden = $('steps').hidden = isGood && !isMissing;
  $('install').classList.toggle('first', !isGood || isMissing);
  $('connect').classList.toggle('first', isGood && !isMissing);
  $('says').textContent = isMissing ? 'Install the newest Draken, then tap Connect' : isGood ? 'The drum of your Mac, on your phone' : 'On your Mac: right click, Control remotely. Then scan the code there.';
  if (!isGood) return;
  // Only the app of this name and number is opened by it. Without it, or with an older one, the phone comes back to this page, with ?get.
  const back = encodeURIComponent(`${location.origin}${location.pathname}?get#${letters}`);
  $('connect').href = `intent:${letters}#Intent;scheme=draken${APP};package=local.draken.phone;S.browser_fallback_url=${back};end`;
}
addEventListener('hashchange', stand);
stand();

// The octopus as the Mac draws it: 18 by 14 pixels.
const HALF = ['.....####', '...######', '..#######', '.########', '.########', '.########', '..#######', '...######', '.#.#.##.#', '#..#.#..#', '#.#..#.#.', '.#.#..#.#', '.#..#.#..', '..#..#..#'];
const EYES = [[3, 4], [6, 2], [6, 5], [10, 2], [10, 5], [13, 4]];
const inBody = (x, y) => HALF[y]?.[x < 9 ? x : 17 - x] === '#';
const g = $('octopus').getContext('2d'), size = 10;
const box = (x, y, w, h) => g.fillRect(Math.round((x + 1.5) * size), Math.round((y + 2) * size), Math.round(w * size), Math.round(h * size));
for (let y = 0; y < 14; y++) for (let x = 0; x < 18; x++) {
  if (!inBody(x, y)) continue;
  g.fillStyle = !inBody(x, y - 1) ? '#a7ecff' : !inBody(x, y + 1) || (y > 1 && x > 9 && !inBody(x + 1, y)) ? '#2e7d94' : '#4fd8ff';
  box(x, y, 1.04, 1.04);
}
for (const [x, y] of EYES) {
  g.fillStyle = '#061114'; box(x - .3, y - .3, 2.6, 2.6);
  g.fillStyle = '#ff5146'; box(x, y, 2, 2);
}
}
