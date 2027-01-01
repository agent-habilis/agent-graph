# visage design system, vendored

`system.css` is the design system of visage: static CSS, no build, no web fonts.
It is the copy of agent-gossip (`packages/web/vendor/visage/system.css`), byte
for byte. Do not edit it here: change visage first, then copy.

`site-footer.css` has the rules of the shared footer, which this `system.css` is
too old to have. The component is `visage/site-footer`, of the git dependency.

The view library, visage-dom, is not vendored. It is the `visage` git dependency
in `../../package.json`.
