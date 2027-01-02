/**
 * Draws the 2 raster images of the site with Chrome, from the mascot and the
 * colours of the site: the touch icon, and the preview image for links in
 * chats. Run `bun run images` after a change of either, on a Mac for the rounded
 * font, and commit the result. `CHROME` names another binary.
 */
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'

import { renderToString } from 'visage-dom/server'

import { brandCss } from '../src/client/brand.ts'
import { mascotLarge } from '../src/client/components/mascot/index.ts'

const CHROME = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
const OUT = path.join(import.meta.dir, '..', 'src', 'static', 'images')

// The size is on the body: a window of Chrome is never narrower than 500 px.
const page = (width: number, height: number, css: string, body: string) => `<!doctype html>
<meta charset="utf-8" />
<style>
${brandCss()}
body { position: relative; margin: 0; width: ${width}px; height: ${height}px; overflow: hidden; background: var(--ground); color: var(--on-brand);
       font-family: ui-rounded, -apple-system, system-ui, sans-serif; }
.mascot { position: absolute; inset: 0 0 0 auto; height: 100%; }
${css}
</style>
${body}`

const mascot = renderToString(mascotLarge())

const IMAGES = [
  // iOS rounds the corners itself.
  { name: 'apple-touch-icon.png', width: 180, height: 180, html: page(180, 180, '.mascot { width: 100%; }', mascot) },
  {
    name: 'og.png',
    width: 1200,
    height: 630,
    html: page(
      1200,
      630,
      `h1 { position: absolute; left: 80px; top: 130px; margin: 0; font-size: 148px; line-height: 0.92; letter-spacing: -0.03em; }
p { position: absolute; left: 84px; top: 450px; margin: 0; font-size: 36px; font-weight: 700; }
.mascot { width: 590px; -webkit-mask: linear-gradient(to right, transparent, #000 12%); mask: linear-gradient(to right, transparent, #000 12%); }
.mascot-lead { filter: drop-shadow(0 14px 22px var(--shade)); }`,
      `${mascot}<h1>agent-<br />graph</h1><p>Agents that work as a team.</p>`,
    ),
  },
]

/**
 * Chrome says when the picture is written, and that is the end of its work: it is
 * stopped there. Its own exit can hang, and after 10 s Chrome ends itself with an
 * error, though the picture is good. Its helpers outlive it for some seconds, so
 * it gets a process group of its own, and the whole group is stopped.
 */
async function draw(...args: string[]) {
  const chrome = Bun.spawn([CHROME, '--headless=new', '--hide-scrollbars', ...args], { stdout: 'ignore', stderr: 'pipe', detached: true })
  const decoder = new TextDecoder()
  let said = ''
  let written = false
  // To the end of the stream: nothing of Chrome runs then, and the profile can be deleted.
  for await (const chunk of chrome.stderr) {
    said += decoder.decode(chunk, { stream: true })
    if (!written && / bytes written to file /.test(said)) {
      written = true
      stopGroup(chrome.pid)
    }
  }
  await chrome.exited
  if (!written) throw new Error(`Chrome drew no picture:\n${said}`)
}

/**
 * Stop the process group `pid`, which may have ended by itself: then the error is
 * ESRCH, or on macOS EPERM, for as long as nobody has read its exit code.
 */
function stopGroup(pid: number) {
  try {
    process.kill(-pid, 'SIGKILL')
  } catch (error) {
    if (!['ESRCH', 'EPERM'].includes((error as NodeJS.ErrnoException).code ?? '')) throw error
  }
}

const folder = await mkdtemp(path.join(tmpdir(), 'agent-graph-images-'))
try {
  for (const { name, width, height, html } of IMAGES) {
    const source = path.join(folder, 'page.html')
    await Bun.write(source, html)
    await draw(
      `--user-data-dir=${path.join(folder, 'profile')}`,
      `--window-size=${width},${height}`,
      `--screenshot=${path.join(OUT, name)}`,
      `file://${source}`,
    )
    console.log(`  src/static/images/${name} (${width} x ${height})`)
  }
} finally {
  await rm(folder, { recursive: true, force: true })
}
