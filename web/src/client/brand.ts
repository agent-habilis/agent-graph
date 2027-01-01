/**
 * The colours of the site, in one place. The build writes them as variables
 * into site.css, and the mascot takes its tones from here, also for the
 * favicon, which no stylesheet reaches.
 */
export const BRAND = {
  /** Buttons, symbols and links, on a dark card. */
  accent: '#ff504e',
  /** Words on the accent and on the hero. */
  onAccent: '#17171a',
  /** The ground of the hero and of the icon, from its top to its bottom. */
  groundTop: '#ff4d42',
  groundBottom: '#e8262e',
  /** What the mascot casts on the hero. */
  shade: 'rgb(90 0 8 / 0.3)',
} as const

/** The mascot on the red ground. */
export const LIGHT = { lead: '#fff', team: '#ff9488', eyes: '#1c1c1e' }
/** The mascot on a dark ground. */
export const DARK = { lead: '#ff504e', team: '#8c2226', eyes: '#1c1c1e' }

export const brandCss = () => `:root {
  --accent: ${BRAND.accent};
  --on-accent: ${BRAND.onAccent};
  --ground: linear-gradient(${BRAND.groundTop}, ${BRAND.groundBottom});
  --shade: ${BRAND.shade};
}
`
