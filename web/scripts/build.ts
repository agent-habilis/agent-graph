/**
 * Writes the site into `dist/`, as files that any static host can serve:
 *
 * - `index.html`, `404.html`, `docs/index.html`, `docs/<name>/index.html`
 * - `home.js`, `docs.js` and their chunks: they hydrate only the copy buttons,
 *   the menu and the toast
 * - `visage.css` (the design system), `site.css`, `docs.css`, `site-large-text.css`
 * - `favicon.svg`, and the images that scripts/images.ts draws
 */
import { mkdir, rm } from 'node:fs/promises'
import path from 'node:path'

import { brandCss } from '../src/client/brand.ts'
import { renderPages } from '../src/server/render-pages.tsx'

const WEB = path.join(import.meta.dir, '..')
const SITE = 'https://agent-graph.dev'

const asset = (name: string) => Bun.file(path.join(WEB, 'src', 'static', name))
const text = (name: string) => asset(name).text()

/**
 * A stylesheet with each `url("/icons/<name>.svg")` inlined as a data URL. An
 * icon is a CSS mask, and a mask that has to be fetched again draws nothing
 * until the answer comes: a restyle made the icons blink.
 */
async function withIcons(css: string): Promise<string> {
  const pattern = /url\("\/icons\/([\w-]+\.svg)"\)/g
  const names = [...new Set([...css.matchAll(pattern)].map((match) => match[1]!))]
  const inlined = new Map(
    await Promise.all(
      names.map(async (icon) => {
        const svg = (await text(`icons/${icon}`)).replace(/<!--.*?-->/gs, '').replace(/\s+/g, ' ').trim()
        return [icon, `url("data:image/svg+xml,${encodeURIComponent(svg)}")`] as const
      }),
    ),
  )
  return css.replace(pattern, (_, icon: string) => inlined.get(icon)!)
}

const TITLE = 'agent-graph — Turn separate agents into a team.'
const DESCRIPTION =
  'Turn separate AI agents into a team. Write in Markdown who does what and who talks to whom, and each agent takes its place.'

type Page = { title: string; description: string; html: string; href?: string; script?: string; styles?: string[] }

/** The template with its `{{NAME}}` places filled in. */
async function document({ title, description, html, href, script, styles = [] }: Page): Promise<string> {
  const head = [
    ...styles.map((style) => `<link rel="stylesheet" href="/${style}" />`),
    ...(href ? [`<link rel="canonical" href="${SITE}${href}" />`, `<meta property="og:url" content="${SITE}${href}" />`] : []),
  ]
  const places: Record<string, string> = {
    TITLE: Bun.escapeHTML(title),
    DESCRIPTION: Bun.escapeHTML(description),
    HEAD: head.join('\n    '),
    PAGE: html,
    SCRIPT: script ? `<script type="module" src="/${script}"></script>` : '',
  }
  return (await text('page.html')).replace(/\{\{([A-Z]+)\}\}/g, (_, name: string) => places[name]!)
}

/** A style sheet of visage, as vendored. */
const vendored = (name: string) => Bun.file(path.join(WEB, 'vendor', 'visage', name)).text()

export async function buildSite(out: string): Promise<string[]> {
  const { home, missing, docs, scripts, favicon } = await renderPages()
  const files: Record<string, string | Blob> = {
    'index.html': await document({ title: TITLE, description: DESCRIPTION, html: home, href: '/', script: 'home.js' }),
    '404.html': await document({ title: 'Page not found — agent-graph', description: DESCRIPTION, html: missing }),
    'visage.css': (await Promise.all(['system.css', 'site-article.css', 'site-footer.css', 'site-features.css'].map(vendored))).join('\n'),
    'site-large-text.css': await vendored('site-large-text.css'),
    'site.css': brandCss() + (await withIcons(await text('site.css'))),
    'docs.css': await withIcons(await text('docs.css')),
    'favicon.svg': favicon,
    'apple-touch-icon.png': asset('images/apple-touch-icon.png'),
    'og.png': asset('images/og.png'),
    ...scripts,
  }
  for (const { href, title, description, html } of docs) {
    files[`${href.slice(1)}/index.html`] = await document({
      title: `${title} — agent-graph`,
      description,
      html,
      href,
      script: 'docs.js',
      styles: ['docs.css'],
    })
  }
  await rm(out, { recursive: true, force: true })
  await mkdir(out, { recursive: true })
  await Promise.all(Object.entries(files).map(([name, body]) => Bun.write(path.join(out, name), body)))
  return Object.keys(files)
}

if (import.meta.main) {
  for (const name of await buildSite(path.join(WEB, 'dist'))) console.log(`  dist/${name}`)
}
