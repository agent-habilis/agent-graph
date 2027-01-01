/** The page for an address that the site does not have: `404.html`, which a static host answers with. */
import { component } from 'visage-dom'
import { SiteFooter } from 'visage/site-footer'

import { SiteBar } from '../../components/site-bar/index.tsx'

const hidden = { 'aria-hidden': 'true' }

export const NotFoundPage = component(function* NotFoundPage() {
  yield () => (
    <>
      <SiteBar />
      <main class="alone" id="main" attrs={{ tabindex: '-1' }}>
        <div class="empty">
          <span class="i-badge" attrs={hidden}>
            <span class="i i-circle-question"></span>
          </span>
          <h1 class="h3">Page not found</h1>
          <p>There is no such page on this site.</p>
        </div>
        <a class="btn btn--primary btn--lg" href="/">
          Go to Home
          <span class="i i-arrow-right" attrs={hidden}></span>
        </a>
      </main>
      <SiteFooter site="agent-graph" />
    </>
  )
})
