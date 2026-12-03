// Expected colours read from the sources of truth (design/catalog.json and the generated
// static/css/tokens.css), so the specs follow a palette or style re-tune without new literals.
import { readFileSync } from 'node:fs';

const catalog = JSON.parse(readFileSync('design/catalog.json', 'utf8'));
const tokensCss = readFileSync('static/css/tokens.css', 'utf8');

/** `#RRGGBB` as the browser reports it in computed styles. */
export const rgb = (hex: string) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(', ')})`;

/** A palette's light source colours (`main`, `second`, `second_ui`). */
export const light = (palette: string): { main: string; second: string; second_ui: string } =>
  catalog.palettes.find((p: { id: string }) => p.id === palette).light;

/** A style's neutrals in one mode (`bg`, `surface`, `fg`, …), from the catalog. */
export const neutrals = (style: string, mode: 'light' | 'dark'): Record<string, string> =>
  catalog.styles.find((s: { id: string }) => s.id === style).neutrals[mode];

/** A derived dark palette token (`main`, `second-ui`, …) as tokens.css writes it. */
export function dark(palette: string, name: string): string {
  // The block may also list `[data-pal="…"]` (012 T045 previews) before its brace.
  const block = new RegExp(`:root\\[data-theme="dark"\\]\\[data-palette="${palette}"\\][^{]*\\{([^}]*)\\}`).exec(tokensCss);
  const value = block && new RegExp(`--mb-${name}: (#[0-9A-Fa-f]{6});`).exec(block[1]);
  if (!value) throw new Error(`no dark --mb-${name} for ${palette} in tokens.css`);
  return value[1];
}
