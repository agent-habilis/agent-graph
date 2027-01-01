# visage design system, vendored

`system.css` is the design system of visage: static CSS, no build, no web fonts.
It is the copy of agent-gossip (`packages/web/vendor/visage/system.css`), byte
for byte, but for the block of forced colours in section 14, which is the newer
one of visage. Do not edit it here: change visage first, then copy.

`site-article.css`, `site-footer.css`, `site-features.css` and `site-large-text.css`
have the rules of the tables and code boxes of an article, of the shared footer, of
the shared features and of very large text, which this `system.css` is too old to have. `site-large-text.css` is the last sheet of a page. The components
are `visage/site-footer` and `visage/site-features`, of the git dependency.

The view library, visage-dom, is not vendored. It is the `visage` git dependency
in `../../package.json`.
