// What spoken words mean, from the words, the names of the keys and the names of the terminals. It touches nothing.

export const plainly = text => text.toLowerCase().replace(/[^\p{L}\p{N} ]/gu, '').replace(/ +/g, ' ').trim();

// The one key whose words begin with what was said, in whole words. Nobody's when it is the beginning of two.
export function keyOf(text, keys) {
  const said = plainly(text);
  const found = said ? keys.flatMap((key, at) => (plainly(key) + ' ').startsWith(said + ' ') ? [at] : []) : [];
  return found.length === 1 ? found[0] : null;
}

export const isDrum = text => /^(back to )?(the )?drum$/.test(plainly(text));

// The first of these names that "open" or "go to" was said with.
export function nameOf(text, names) {
  const name = plainly(text).match(/^(?:open|go to) (.+)$/)?.[1];
  const at = name ? names.findIndex(one => plainly(one) === name) : -1;
  return at < 0 ? null : at;
}

// ---- an answer to a question ----

const YES = ['yes', 'yeah', 'yep', 'yup', 'sure', 'ok', 'okay', 'allow', 'approve', 'accept', 'proceed', 'continue', 'confirm'];
const NO = ['no', 'nope', 'nah', 'dont', 'not', 'never', 'stop', 'cancel', 'reject', 'deny', 'decline'];
const NOT = ['no', 'dont', 'not', 'never', 'without'];
// Words that stand in every second sentence say nothing of a choice.
const LIGHT = new Set([...YES, ...NO, ...NOT, ...('the a an and or but to for of in on it its is be i you me my this that with please then just go ahead do now so well of course thanks thank would like want option choice number answer').split(' ')]);
// "to" and "for" are how a phone writes down a spoken two and four. Alone they may be anything: then the key is shown.
const SOUNDS = ['to', 'too', 'for'];
const NUMBERS = [[], ['one', 'first'], ['two', 'second', 'to', 'too'], ['three', 'third'], ['four', 'fourth', 'for'], ['five', 'fifth'], ['six', 'sixth'], ['seven', 'seventh'], ['eight', 'eighth'], ['nine', 'ninth']];
const CLEAR = .6; // of the words that say something so many stand in the choice: with half of them it is a guess

const wordsOf = text => plainly(text.replace(/[-\u2013\u2014/_.:]/g, ' ').replace(/\bdo not\b/gi, 'dont')).split(' ').filter(Boolean);
const numberOf = word => /^\d+$/.test(word) ? +word : NUMBERS.findIndex(names => names.includes(word));
const weighty = words => [...new Set(words.filter(word => !LIGHT.has(word)))];
const isLike = (a, b) => a === b || (Math.min(a.length, b.length) >= 4 && (a.startsWith(b) || b.startsWith(a)));
const isNot = words => words.slice(1).some(word => NOT.includes(word));
const sideOf = words => NO.includes(words[0]) ? 'no' : YES.includes(words[0]) || /^(go ahead|go on|do it|of course)\b/.test(words.join(' ')) ? 'yes' : null;

// The number that was said, when nothing else was: "three", "number three", "the third one".
function numberIn(said) {
  const rest = said.filter(word => !['the', 'take', 'number', 'option', 'choice', 'answer', 'please'].includes(word));
  if (rest.length === 2 && rest[1] === 'one') rest.pop();
  const number = rest.length === 1 ? numberOf(rest[0]) : -1;
  return number < 0 ? null : number;
}

// What was said to a question: {one} is the choice it takes, {either} are those that could be meant, and null is words
// of the operator's own. A no never takes a yes, nor a yes a no.
export function choiceOf(text, choices) {
  const said = wordsOf(text); if (!said.length) return null;
  const all = choices.map((choice, at) => { const words = wordsOf(choice.replace(/\s*\([^)]*\)$/, '')); return {at, words, side: sideOf(words), weight: weighty(words)}; });
  const mine = sideOf(said), weight = weighty(said), ofMine = all.filter(one => mine && one.side === mine);
  const either = some => ({either: [...new Set(some.map(one => one.at))].sort((a, b) => a - b)}), takes = one => ({one: one.at});

  const exact = all.filter(one => one.words.join(' ') === said.join(' ')), number = numberIn(said);
  if (number !== null) {
    const named = all[number - 1]; if (!named) return either(all);
    if (said.length === 1 && SOUNDS.includes(said[0])) return either([named]);
    return exact.length && exact[0] !== named ? either([...exact, named]) : takes(named);
  }
  if (exact.length === 1) return takes(exact[0]);
  // "No. 3" is how a phone may write down "number three".
  if (said.length === 2 && said[0] === 'no' && all[numberOf(said[1]) - 1]) { const named = all[numberOf(said[1]) - 1]; return named.side === 'no' ? takes(named) : either([named, ...ofMine]); }
  // Cut off in the middle.
  if (['and', 'but', 'or', 'with'].includes(said.at(-1))) return ofMine.length ? either(ofMine) : null;
  if (!weight.length) {
    const plain = ofMine.filter(one => !one.weight.length);
    return !ofMine.length ? null : ofMine.length === 1 ? takes(ofMine[0]) : plain.length === 1 ? takes(plain[0]) : either(ofMine);
  }
  const begins = all.filter(one => (one.words.join(' ') + ' ').startsWith(said.join(' ') + ' '));
  if (begins.length) return begins.length === 1 ? takes(begins[0]) : either(begins);

  const fits = all.map(one => weight.filter(word => one.weight.some(other => isLike(word, other))).length), most = Math.max(...fits);
  // Yes, and words that stand in no choice: as words of their own they would undo the yes.
  if (!most || most < CLEAR * weight.length) return mine === 'yes' && ofMine.length ? either(ofMine) : null;
  const best = all.filter(one => fits[one.at] === most);
  const good = best.filter(one => !(mine && one.side && one.side !== mine) && isNot(one.words) === isNot(said));
  const whole = good.filter(one => one.weight.length === weight.length);
  if (good.length === 1 && best.length === 1) return takes(good[0]);
  return whole.length === 1 ? takes(whole[0]) : either(good.length === best.length ? best : [...best, ...ofMine]);
}
