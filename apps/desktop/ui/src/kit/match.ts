/** Without accents and capitals, so that "resume" finds "Résumé". */
export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** How well one word fits a text. 0 does not fit. */
function scoreWord(word: string, text: string): number {
  const at = text.indexOf(word);
  if (at === 0) return text.length === word.length ? 5 : 4;
  if (at > 0) return /[\p{L}\p{N}]/u.test(text.charAt(at - 1)) ? 2 : 3;
  let next = 0;
  for (const letter of text) {
    if (letter === word.charAt(next)) next += 1;
    if (next === word.length) return 1;
  }
  return 0;
}

/** How well a query fits the words of an item, the first of which is its title.
 * Every word of the query has to fit somewhere. */
export function score(query: readonly string[], texts: readonly string[]): number {
  let sum = 0;
  for (const word of query) {
    let best = 0;
    texts.forEach((text, index) => {
      // The letters of a word may lie apart only in the title.
      const fit = scoreWord(word, text);
      if (index === 0) best = Math.max(best, fit * 2);
      else if (fit > 1) best = Math.max(best, fit);
    });
    if (best === 0) return 0;
    sum += best;
  }
  return sum;
}

export function queryWords(text: string): string[] {
  return fold(text)
    .split(/\s+/)
    .filter((word) => word !== "");
}

/** The items that fit, best first, and in their own order where they fit
 * equally well. */
export function filterRanked<T>(
  items: readonly T[],
  text: string,
  wordsOf: (item: T) => readonly string[],
): T[] {
  const query = queryWords(text);
  if (query.length === 0) return [...items];
  return items
    .map((item) => ({ item, points: score(query, wordsOf(item).map(fold)) }))
    .filter(({ points }) => points > 0)
    .sort((a, b) => b.points - a.points)
    .map(({ item }) => item);
}
