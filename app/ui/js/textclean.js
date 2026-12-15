// Repairs to text taken from a PDF: words split by a hyphen at the end of a line, and accents
// that the file draws as separate characters. Used for quotations captured in the Reader.

// Spacing accents that some PDFs put before the letter they belong to ("Salda˜na").
const ACCENTS = { "\u02DC": "\u0303", "~": "\u0303", "\u00B4": "\u0301", "\u02CA": "\u0301", "`": "\u0300", "\u02CB": "\u0300", "\u00A8": "\u0308", "\u02C6": "\u0302", "^": "\u0302", "\u02C7": "\u030C", "\u02D8": "\u0306", "\u02DA": "\u030A", "\u00B8": "\u0327", "\u02DD": "\u030B" };

// First parts that keep their hyphen ("self-report"), because the hyphen is usually the writer's.
const KEEP = new Set(["self", "well", "non", "co", "semi", "multi", "cross", "long", "short", "high", "low", "post", "pre", "anti", "ex", "half", "two", "three", "four", "five", "one", "first", "second", "third", "peer", "face", "decision", "problem", "evidence", "data", "theory", "team", "full", "part", "open", "large", "small", "mid", "quasi", "meta", "socio", "in", "on", "by", "to", "follow"]);

/** The text with split words joined and separate accents put on their letters. */
export function repairText(text) {
  let s = String(text || "");
  // An accent before or after its letter; joined only when the two make one real letter.
  s = s.replace(/(\p{L})\s?([\u02DC\u00B4\u02CA\u02CB\u00A8\u02C6\u02C7\u02D8\u02DA\u00B8\u02DD])\s?(\p{L})/gu, (m, a, d, b) => {
    const c = (b + ACCENTS[d]).normalize("NFC");
    if (c.length === 1) return a + c;
    // Some files put the accent after its letter. An acute there is more often an apostrophe.
    const before = (a + ACCENTS[d]).normalize("NFC");
    return before.length === 1 && d !== "\u00B4" ? before + b : m;
  });
  s = s.normalize("NFC").replace(/\u00AD\s*/g, "");
  // "unexpect- edly": a hyphen then a space inside a word was the end of a line.
  s = s.replace(/(\p{L}+)[-\u2010]\s+(\p{Ll}+)/gu, (m, a, b) => {
    if (/^(and|or|to|und|oder|y|o|et|ou|e)$/.test(b)) return m;
    return KEEP.has(a.toLowerCase()) ? `${a}-${b}` : a + b;
  });
  return s;
}
