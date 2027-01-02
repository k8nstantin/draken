// What holds for every button of the page: a key counts only when the finger went down on it and came up on it, one
// that has just come under the finger is deaf for a moment, and a light goes out from where it was touched.
import {el, still} from './base.js';

const DEAF = 600;
let under = null, onKey = false, lifted = () => {};
const came = new WeakMap();
export const isOnKey = () => onKey;
export const isYoung = since => Date.now() - since < DEAF;
export const isDeaf = b => isYoung(came.get(b) || 0);
export function onLift(does) { lifted = does; }

// It has come or changed: seen to come, and deaf until then.
export function fresh(...buttons) {
  for (const b of buttons) { came.set(b, Date.now()); b.classList.remove('fresh'); void b.offsetWidth; b.classList.add('fresh'); }
}

for (const end of ['pointerup', 'pointercancel']) document.addEventListener(end, () => { if (onKey) { onKey = false; setTimeout(lifted); } }, true);
document.addEventListener('pointerdown', e => {
  under = e.target.closest?.('button') || null; onKey = !!under?.closest('#deck');
  if (under && isDeaf(under)) { under = null; onKey = false; e.preventDefault(); e.stopImmediatePropagation(); }
}, true);
document.addEventListener('click', e => {
  const b = e.target.closest?.('button');
  if (e.detail && b && b !== under) { e.preventDefault(); e.stopPropagation(); }
  under = null;
}, true);

document.addEventListener('pointerdown', e => {
  const b = e.target.closest?.('.press,#calls.calls,#undo,#new,#back,#others,#map button,.key');
  if (!b || still) return;
  const r = b.getBoundingClientRect(), w = el('span', 'wave');
  w.style.left = e.clientX - r.left + 'px'; w.style.top = e.clientY - r.top + 'px';
  b.append(w); setTimeout(() => w.remove(), 520);
}, true);

// A button that has to be held, so that a thumb beside it ends nothing. A reader of the screen presses without holding.
export function holdable(b, does, buzz) {
  let holds = 0;
  b.onpointerdown = e => { e.preventDefault(); b.setPointerCapture(e.pointerId); b.classList.add('holds', 'down'); buzz(8); holds = setTimeout(() => { b.classList.remove('holds', 'down'); buzz([20, 40, 20]); does(); }, 600); };
  b.onpointerup = b.onpointercancel = () => { clearTimeout(holds); b.classList.remove('holds', 'down'); };
  b.oncontextmenu = e => e.preventDefault(); b.onclick = e => { if (!e.detail) does(); };
}
