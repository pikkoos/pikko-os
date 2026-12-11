// An app's tile: its first letter on a colour picked from its name (the Apps
// grid and the Force quit dialog draw the same one).
export const TONES = ["sky", "coral", "peach", "mist"] as const;

export function tile(name: string): { letter: string; tone: (typeof TONES)[number] } {
  const first = new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(name)[Symbol.iterator]().next();
  const letter = first.done ? "?" : first.value.segment.toLocaleUpperCase();
  let h = 0;
  for (const c of name) h = (h * 31 + (c.codePointAt(0) ?? 0)) >>> 0;
  return { letter, tone: TONES[h % TONES.length]! };
}
