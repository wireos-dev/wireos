// Text broken into lines within a width. A text layer of ViewWire's
// draws one line, and the model's replies are longer than one, so the
// system UI breaks them itself, with an estimate of each character's
// advance: the app cannot measure text, which only the display can.
// The display's measured sizes could refine it later.
//
// Words break at spaces, and an ideographic or kana character, which
// has none around it, breaks anywhere; a word longer than a line breaks
// between its characters.

/** The advance of a character of the Latin, Greek, and Cyrillic
 * scripts, and of most others, as a share of the font size: the
 * estimate a label of ViewWire's makes. */
export const NARROW_ADVANCE = 0.55;
/** The advance of an ideograph, a kana, a Hangul syllable, or a
 * full-width form: one em. */
export const WIDE_ADVANCE = 1;

/** Whether `character` takes a full em: CJK, kana, Hangul, full-width
 * forms, and emoji. The ranges are Unicode's blocks: Hangul Jamo; CJK
 * Radicals Supplement to Yi Radicals; Hangul Syllables; CJK
 * Compatibility Ideographs; CJK Compatibility Forms; the full-width forms
 * of Halfwidth and Fullwidth Forms, in two parts; Miscellaneous Symbols
 * and Pictographs to Symbols and Pictographs Extended-A, the emoji; and
 * the Supplementary and Tertiary Ideographic Planes. */
export function isWide(character: string): boolean {
  const code = character.codePointAt(0) ?? 0;
  return (
    (code >= 0x1100 && code <= 0x115f) ||
    (code >= 0x2e80 && code <= 0xa4cf) ||
    (code >= 0xac00 && code <= 0xd7a3) ||
    (code >= 0xf900 && code <= 0xfaff) ||
    (code >= 0xfe30 && code <= 0xfe4f) ||
    (code >= 0xff00 && code <= 0xff60) ||
    (code >= 0xffe0 && code <= 0xffe6) ||
    (code >= 0x1f300 && code <= 0x1faff) ||
    (code >= 0x20000 && code <= 0x3fffd)
  );
}

/** The estimated width of `text` in a font of `size`. */
export function widthOf(text: string, size: number): number {
  let ems = 0;
  for (const character of text) {
    ems += isWide(character) ? WIDE_ADVANCE : NARROW_ADVANCE;
  }
  return ems * size;
}

/** The pieces of `paragraph` that a line may break between: words with
 * the spaces after them, and each wide character alone. */
function pieces(paragraph: string): string[] {
  const found: string[] = [];
  let word = "";
  for (const character of paragraph) {
    if (isWide(character)) {
      if (word !== "") {
        found.push(word);
        word = "";
      }
      found.push(character);
    } else if (character === " ") {
      found.push(`${word} `);
      word = "";
    } else {
      word += character;
    }
  }
  if (word !== "") {
    found.push(word);
  }
  return found;
}

/** `text` broken into lines no wider than `width`, in a font of `size`:
 * at its own line breaks, then where words allow. At most `most` lines,
 * the last ending in "…" if the text goes on. */
export function wrap(
  text: string,
  width: number,
  size: number,
  most = Number.POSITIVE_INFINITY,
): string[] {
  const lines: string[] = [];
  const room = Math.max(width, size);
  for (const paragraph of text.split("\n")) {
    let line = "";
    const finish = () => {
      lines.push(line.trimEnd());
      line = "";
    };
    for (const piece of pieces(paragraph)) {
      if (widthOf((line + piece).trimEnd(), size) <= room) {
        line += piece;
        continue;
      }
      if (line !== "") {
        finish();
      }
      // A piece longer than a line breaks between its characters.
      let rest = piece;
      while (widthOf(rest.trimEnd(), size) > room) {
        let fits = "";
        for (const character of rest) {
          if (widthOf(fits + character, size) > room && fits !== "") {
            break;
          }
          fits += character;
        }
        lines.push(fits);
        rest = rest.slice(fits.length);
      }
      line = rest;
    }
    finish();
  }
  if (lines.length <= most) {
    return lines;
  }
  const kept = lines.slice(0, most);
  const last = kept[most - 1] ?? "";
  let cut = last;
  while (cut !== "" && widthOf(`${cut}\u2026`, size) > room) {
    cut = [...cut].slice(0, -1).join("");
  }
  kept[most - 1] = `${cut.trimEnd()}\u2026`;
  return kept;
}
