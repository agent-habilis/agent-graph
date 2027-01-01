/**
 * The menu of the bar on a narrow screen of the docs, the same on the 4 sites:
 * one list, with the pages of the docs indented under Docs, as a group for a
 * screen reader too. Only the open page is marked, and not Docs above it. A
 * `<details>`, so it opens with no script; the script closes it on Escape and on
 * a press outside.
 */
import { component } from 'visage-dom'

export type DocLink = { href: string; title: string }

export const SiteMenu = component<{ pages: DocLink[]; open: string }>(function* SiteMenu(props) {
  const link = (href: string, title: string, open = false) => (
    <a class="pill" href={href} attrs={open ? { 'aria-current': 'page' } : {}}>
      {title}
    </a>
  )
  const render = () => (
    <details class="site-menu">
      <summary class="icon-btn" attrs={{ 'aria-label': 'Menu' }}>
        <span class="i i-menu" attrs={{ 'aria-hidden': 'true' }}></span>
      </summary>
      <div class="site-menu-panel glass">
        {link('/', 'Home')}
        {link('/docs', 'Docs')}
        <div class="site-menu-group" role="group" attrs={{ 'aria-label': 'Docs' }}>
          {props.pages.map(({ href, title }) => link(href, title, href === props.open))}
        </div>
      </div>
    </details>
  )
  yield this.client(render)
  const close = (event: Event) => {
    const menu = document.querySelector<HTMLDetailsElement>('.site-menu')
    if (!menu?.open) return
    if (event instanceof KeyboardEvent) {
      if (event.key !== 'Escape') return
      menu.querySelector('summary')?.focus()
    } else if (event.target instanceof Node && menu.contains(event.target)) return
    menu.open = false
  }
  document.addEventListener('keydown', close, { signal: this.aborted })
  document.addEventListener('pointerdown', close, { signal: this.aborted })
  // The list beside the text has the same pages: where it is longer than the window, it starts at the open one.
  requestAnimationFrame(() => {
    const list = document.querySelector<HTMLElement>('.sidebar')
    const row = list?.querySelector<HTMLElement>('[aria-current]')
    if (list && row) list.scrollTop = row.offsetTop - (list.clientHeight - row.offsetHeight) / 2
  })
  yield render
})
