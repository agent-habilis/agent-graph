/**
 * Serves the built `dist/` on `PORT` (3000), as a static host does: a folder
 * answers with its `index.html`, and a miss with `404.html`.
 */
import path from 'node:path'

const DIST = path.join(import.meta.dir, '..', 'dist')

async function fetch(request: Request): Promise<Response> {
  // The URL has no `..` left in it, and an escaped one names no file here.
  const { pathname } = new URL(request.url)
  for (const name of [pathname, `${pathname}/index.html`]) {
    const file = Bun.file(path.join(DIST, name))
    if (await file.exists()) return new Response(file, { headers: { 'cache-control': 'no-cache' } })
  }
  return new Response(Bun.file(path.join(DIST, '404.html')), { status: 404 })
}

const server = Bun.serve({ hostname: '127.0.0.1', port: Number(process.env.PORT ?? 3000), fetch })
console.log(`serve ${server.url}`)
