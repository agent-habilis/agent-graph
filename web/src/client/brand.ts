/**
 * The colours of the site, in one place. The build writes them as variables
 * into site.css, and the mascot takes its tones from here, also for the
 * favicon, which no stylesheet reaches.
 */
export const BRAND = {
  /** Only for the hero and the mascot: the rest of the interface is neutral (site.css). */
  brand: '#ff9838',
  /** Words on the hero. */
  onBrand: '#17171a',
  /** The ground of the hero and of the icon, from its top to its bottom. */
  groundTop: '#ff9430',
  groundBottom: '#ee7203',
  /** What the mascot casts on the hero. */
  shade: 'rgb(110 45 0 / 0.3)',
} as const

/** The mascot on the orange ground. */
export const LIGHT = { lead: '#fff', team: '#ffb970', eyes: '#1c1c1e' }
/** The mascot on a dark ground. */
export const DARK = { lead: '#ff9838', team: '#8a4508', eyes: '#1c1c1e' }

export const brandCss = () => `:root {
  --brand: ${BRAND.brand};
  --on-brand: ${BRAND.onBrand};
  --ground: linear-gradient(${BRAND.groundTop}, ${BRAND.groundBottom});
  --shade: ${BRAND.shade};
}
`
