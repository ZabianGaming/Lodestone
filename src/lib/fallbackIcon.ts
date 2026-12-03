const FILLER = new Set(["of", "the", "a", "an", "and"]);

/** Up to two initials for a tile without an uploaded icon. */
export function initials(title: string): string {
  const words = title
    .split(/\s+/)
    .map((w) => w.replace(/[^\p{L}\p{N}]/gu, ""))
    .filter(Boolean);
  const meaningful = words.filter((w) => !FILLER.has(w.toLowerCase()));
  const picked = (meaningful.length ? meaningful : words).slice(0, 2);
  return picked.length ? picked.map((w) => w[0].toUpperCase()).join("") : "?";
}

/** A stable colour per id; only the hue varies so every tile has the same weight. */
export function fallbackColor(id: string): string {
  let h = 0;
  for (let i = 0; i < id.length; i++) h = (h * 31 + id.charCodeAt(i)) >>> 0;
  return `hsl(${h % 360} 45% 42%)`;
}
