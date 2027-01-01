/** The page for an address that the site does not have: `404.html`, which a static host answers with. */
import { component } from 'visage-dom'

import { SiteBar } from '../../components/site-bar/index.tsx'
import { SiteFooter } from '../../components/site-footer/index.tsx'

export const NotFoundPage = component(function* NotFoundPage() {
  yield () => (
    <>
      <SiteBar />
      <main class="bento landing" id="main" attrs={{ tabindex: '-1' }}>
        <section class="card span-12 not-found">
          <h1 class="h1">Page not found</h1>
          <div class="quiet">This site has no page at this address.</div>
          <a class="btn btn--primary btn--lg" href="/">
            Go to the home page
          </a>
        </section>
      </main>
      <SiteFooter />
    </>
  )
})
