/**
 * The site bar: visage's glass capsule, with the brand and the 2 parts of the
 * site. The docs, which have pages of their own, give a `menu` that takes the
 * place of the links on a narrow screen (docs.css).
 */
import { type Child, component } from 'visage-dom'

import { mascotMark } from '../mascot/index.ts'

export const SiteBar = component<{ page?: 'home' | 'docs'; docsHref?: string; menu?: Child }>(function* SiteBar(props) {
  /** `page`: this is the open page. `true`: the open page is under it. */
  const pill = (name: string, href: string, current?: 'page' | 'true') => (
    <a class="pill" href={href} attrs={current ? { 'aria-current': current } : {}}>
      {name}
    </a>
  )
  yield () => (
    <header class="sitebar">
      <nav class="sitebar-box" attrs={{ 'aria-label': 'Main' }}>
        <a class="sitebar-name" href="/">
          {mascotMark()}
          agent-graph
        </a>
        {pill('Home', '/', props.page === 'home' ? 'page' : undefined)}
        {pill('Docs', '/docs', props.page !== 'docs' ? undefined : props.docsHref === '/docs' ? 'page' : 'true')}
        {props.menu ?? null}
      </nav>
    </header>
  )
})
