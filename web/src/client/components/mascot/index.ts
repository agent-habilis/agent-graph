/**
 * The mascot of agent-graph: a hive, with the lead as the middle cell and its
 * team around it, cut off by the edge. Every place of the site takes the shape
 * from here: the hero, the site bar and the favicon. The numbers are on the
 * square of 1024 of the app icon.
 */
import { svg } from 'visage-dom'

import { BRAND, DARK, LIGHT } from '../../brand.ts'

type Tones = typeof LIGHT
type Point = readonly [number, number]

const CENTRE = 512
const LEAD = 303.6
const CELL = 287.5
/** From the middle of the lead to the middle of a cell beside it. */
const STEP = 554.3
/**
 * The eyes are circles, `apart` from centre to centre. The 5 sites have the same
 * sizes: as in the app icon, and larger where the mascot is small.
 */
const EYES = { diameter: 112, apart: 192 }
/** 5 px wide and 8 px apart, in the 32 px of the site bar. */
const MARK_EYES = { diameter: 160, apart: 256 }
const FAVICON_EYES = { diameter: 128, apart: 192 }

/** The point at `distance` from the centre, `turn` sixths of a circle from the top. */
const around = ([x, y]: Point, distance: number, turn: number): Point => [
  x + distance * Math.sin((turn * Math.PI) / 3),
  y - distance * Math.cos((turn * Math.PI) / 3),
]

/** A hexagon that stands on a corner, with its corners rounded. */
function hexagon(centre: Point, radius: number): string {
  const corners = [0, 1, 2, 3, 4, 5].map((turn) => around(centre, radius, turn))
  /** On the side from `a` to `b`, at 0.3 of its length. */
  const along = (a: Point, b: Point) => a.map((value, at) => (value + (b[at]! - value) * 0.3).toFixed(1)).join(' ')
  const parts = corners.map((corner, at) => {
    const [before, after] = [corners[(at + 5) % 6]!, corners[(at + 1) % 6]!]
    return `${along(corner, before)}Q${corner.map((value) => value.toFixed(1)).join(' ')} ${along(corner, after)}`
  })
  return `M${parts.join('L')}Z`
}

const MIDDLE: Point = [CENTRE, CENTRE]
const TEAM = [0.5, 1.5, 2.5, 3.5, 4.5, 5.5].map((turn) => hexagon(around(MIDDLE, STEP, turn), CELL)).join('')

const shape = (tones: Tones, eyes: typeof EYES) => [
  svg.path({ d: TEAM, fill: tones.team }),
  svg.path({ class: 'mascot-lead', d: hexagon(MIDDLE, LEAD), fill: tones.lead }),
  ...[-1, 1].map((side) =>
    svg.circle({ cx: CENTRE + (side * eyes.apart) / 2, cy: CENTRE, r: eyes.diameter / 2, fill: tones.eyes }),
  ),
]

/** It fills its box, and what does not fit is cut off. */
const image = (name: string, tones: Tones, eyes: typeof EYES) =>
  svg.svg(
    { class: name, viewBox: '0 0 1024 1024', preserveAspectRatio: 'xMidYMid slice', attrs: { 'aria-hidden': 'true', focusable: 'false' } },
    ...shape(tones, eyes),
  )

/** The large mascot of the hero. */
export const mascotLarge = () => image('mascot', LIGHT, EYES)

/** The mark of the site bar. */
export const mascotMark = () => image('brand-mark', DARK, MARK_EYES)

/** The favicon: the app icon, with its tile. */
export const favicon = () =>
  svg.svg(
    { viewBox: '0 0 1024 1024', role: 'img', attrs: { 'aria-label': 'agent-graph' } },
    svg.clipPath({ id: 'tile' }, svg.rect({ width: 1024, height: 1024, rx: 224 })),
    svg.g({ 'clip-path': 'url(#tile)' }, svg.rect({ width: 1024, height: 1024, fill: BRAND.groundBottom }), ...shape(LIGHT, FAVICON_EYES)),
  )
