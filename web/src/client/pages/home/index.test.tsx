import { expect, test } from 'bun:test'

import { renderToString } from 'visage-dom/server'

import { FEATURES, HomePage } from './index.tsx'

test('the hero leads to the docs and to GitHub, and the bar to Home and Docs', () => {
  document.body.innerHTML = renderToString(HomePage({}))
  const links = (selector: string) => [...document.querySelectorAll(selector)].map((link) => [link.textContent.trim(), link.getAttribute('href')])
  expect(links('.hero a')).toEqual([
    ['Docs', '/docs'],
    ['GitHub', 'https://github.com/agent-habilis/agent-graph'],
  ])
  expect(links('.sitebar .pill')).toEqual([
    ['Home', '/'],
    ['Docs', '/docs'],
  ])
})

test('the texts of the features are about as long as each other', () => {
  for (const { title, text } of FEATURES) {
    expect(text.length, title).toBeGreaterThanOrEqual(71)
    expect(text.length, title).toBeLessThanOrEqual(78)
  }
})
