// The keys: a disc as on a remote control, whose side counts and not the arrow, with Enter in the middle and a ring
// that turns; beside it Esc, Tab, Space and Stop.
import {$, S, app, buzz, isAway, now, stands} from './base.js';
import {key, settle} from './sending.js';
import {bottom} from './screen.js';
import {enterLine, leaveField} from './talk.js';
import {holdable} from './touch.js';

const MIDDLE = 42, HOLDS = 420, EVERY = 130, STEP = Math.PI / 6;
const SIDES = [['up', 0, 'M5 15l7-7 7 7', 50, 15], ['right', 90, 'M9 5l7 7-7 7', 85, 50], ['down', 180, 'M5 9l7 7 7-7', 50, 85], ['left', 270, 'M15 5l-7 7 7 7', 15, 50]];
const SVG = 'http://www.w3.org/2000/svg', disc = $('disc');
let again = 0, dial = null;

const does = name => { if (!isAway() && now()) key(now(), name); };

function openKeys(are) {
  $('keys').hidden = !are; $('toggle').classList.toggle('on', are); $('terminal').classList.toggle('keys', are);
  if (are) leaveField();
  if (S.open !== null) bottom();
}
export const closeKeys = () => openKeys(false);
$('toggle').onclick = () => openKeys($('keys').hidden);

for (const [, , line, x, y] of SIDES) {
  const v = document.createElementNS(SVG, 'svg'), l = document.createElementNS(SVG, 'path');
  v.setAttribute('viewBox', '0 0 24 24'); l.setAttribute('d', line); v.append(l); v.style.left = x + '%'; v.style.top = y + '%'; disc.append(v);
}
disc.append(document.createElement('i'));

const from = e => { const r = disc.getBoundingClientRect(); return [e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2]; };
disc.onpointerdown = e => {
  e.preventDefault(); disc.setPointerCapture(e.pointerId);
  const [x, y] = from(e), isMiddle = Math.hypot(x, y) < MIDDLE;
  buzz(8); dial = isMiddle ? null : {at: Math.atan2(y, x), sum: 0, turned: dial?.turned || 0};
  if (isMiddle) { disc.classList.add('enter'); return enterLine(); }
  const [side, turned] = SIDES[Math.abs(x) > Math.abs(y) ? (x > 0 ? 1 : 3) : (y > 0 ? 2 : 0)];
  disc.style.setProperty('--to', turned + 'deg'); disc.classList.add('lit'); does(side);
  // Held, it goes on.
  again = setTimeout(function more() { does(side); buzz(5); again = setTimeout(more, EVERY); }, HOLDS);
};
disc.onpointermove = e => {
  if (!dial || !e.buttons) return;
  const [x, y] = from(e), at = Math.atan2(y, x);
  let by = at - dial.at; if (by > Math.PI) by -= 2 * Math.PI; if (by < -Math.PI) by += 2 * Math.PI;
  dial.at = at; dial.sum += by; dial.turned += by; disc.style.setProperty('--dial', dial.turned + 'rad');
  while (Math.abs(dial.sum) >= STEP) { clearTimeout(again); disc.classList.remove('lit'); const to = Math.sign(dial.sum); dial.sum -= to * STEP; does(to > 0 ? 'down' : 'up'); buzz(6); }
};
disc.onpointerup = disc.onpointercancel = () => { clearTimeout(again); disc.classList.remove('lit', 'enter'); };

const beside = name => $('keys').querySelector(`[data-key=${name}]`);
for (const [name, says] of [['Esc', 'esc'], ['Space', 'space']]) beside(name).onclick = () => { buzz(8); does(says); };
{
  const tab = beside('Tab'); let isShifted = false, holds = 0;
  tab.addEventListener('pointerdown', () => { isShifted = false; holds = setTimeout(() => { isShifted = true; buzz([10, 30, 10]); does('shift_tab'); }, HOLDS); });
  for (const end of ['pointerup', 'pointercancel']) tab.addEventListener(end, () => clearTimeout(holds));
  tab.oncontextmenu = e => e.preventDefault();
  tab.onclick = () => { if (!isShifted) { buzz(8); does('tab'); } };
}
// Stop is Ctrl C here, whatever stands in the terminal.
holdable($('keys').querySelector('.halt'), () => {
  if (isAway()) return;
  settle(); const p = now(); app.tell({key: {id: p.id, key: 'interrupt'}}); if (p.what === 'agent') stands(p, 'stopped');
}, buzz);
