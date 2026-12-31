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
