/**
 * The pages for the build (scripts/build.ts): the HTML of their components, and
 * the script of each kind of page, which hydrates only its client components.
 */
import path from 'node:path'

import { buildClient } from 'visage-dom/build'
import { renderToString } from 'visage-dom/server'

import { favicon } from '../client/components/mascot/index.ts'
import { docsHtml } from '../client/docs-page.tsx'
import { homeHtml } from '../client/home-page.tsx'
import { NotFoundPage } from '../client/pages/not-found/index.tsx'
import { readDocs } from './docs/index.ts'

/** A page's script, and the chunks it loads later, by file name. */
async function script(page: string): Promise<{ entry: string; chunks: Record<string, string> }> {
  const build = await buildClient({ pages: [path.join(import.meta.dir, '..', 'client', page)] })
  // A warning is a server component that ships for nothing: fail the build.
  if (build.warnings.length > 0) throw new Error(build.warnings.join('\n'))
  const chunks = build.outputs.filter((output) => output !== build.entry)
  return {
    entry: await build.entry.text(),
    chunks: Object.fromEntries(await Promise.all(chunks.map(async (chunk) => [path.basename(chunk.path), await chunk.text()]))),
  }
}

export async function renderPages() {
  const [home, docs, pages] = await Promise.all([script('home-page.tsx'), script('docs-page.tsx'), readDocs()])
  return {
    home: homeHtml(),
    missing: renderToString(<NotFoundPage />),
    docs: pages.map(({ href, title, description }, at) => ({ href, title, description, html: docsHtml(pages, at) })),
    scripts: { 'home.js': home.entry, 'docs.js': docs.entry, ...home.chunks, ...docs.chunks },
    favicon: renderToString(favicon()),
  }
}
