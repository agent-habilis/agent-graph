# visage design system, vendored

`system.css` is the design system of visage: static CSS, no build, no web fonts.
It is the copy of agent-gossip (`packages/web/vendor/visage/system.css`), byte
for byte, but for the block of forced colours in section 14, which is the newer
one of visage. Do not edit it here: change visage first, then copy.

`site-footer.css` and `site-features.css` have the rules of the shared footer and
of the shared features, which this `system.css` is too old to have. The components
are `visage/site-footer` and `visage/site-features`, of the git dependency.

The view library, visage-dom, is not vendored. It is the `visage` git dependency
in `../../package.json`.
