/** Letters that nobody can see, or that change the order of the others. */
const hidden =
  /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\u00a0\u034f\u115f\u1160\u1680\u17b4\u17b5\u2000-\u200a\u202f\u205f\u3000\u3164\ufe00-\ufe0f\uffa0\u{e0100}-\u{e01ef}]/u;
const joinsEmoji = /\p{Extended_Pictographic}[\u{1f3fb}-\u{1f3ff}]?$/u;

export type Piece = { kind: "text"; text: string } | { kind: "code"; code: string };

/** Splits a text so that every hidden character can be shown as its code. A
 * line break stays one, except at the end, where nobody could see it. */
export function exactPieces(text: string): Piece[] {
  const pieces: Piece[] = [];
  let plain = "";
  let at = 0;
  for (const letter of text) {
    at += letter.length;
    const isBreak = letter === "\n" && text.slice(at).trimStart() !== "";
    const isEmoji = (letter === "\ufe0f" || letter === "\u200d") && joinsEmoji.test(plain);
    if (isBreak || isEmoji || !hidden.test(letter)) {
      plain += letter;
      continue;
    }
    if (plain !== "") pieces.push({ kind: "text", text: plain });
    plain = "";
    const code = (letter.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0");
    pieces.push({ kind: "code", code: `U+${code}` });
  }
  if (plain !== "") pieces.push({ kind: "text", text: plain });
  return pieces;
}
