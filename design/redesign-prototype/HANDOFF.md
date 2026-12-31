# Nazif redesign: handoff to the build

Approved by Tamer 2026-12-31 ("pefect do it"). Prototype: https://claude.ai/artifact/EaaqM5KRaYJi25zH2xAbJk
The source here is the spec: open index.html in a browser. Its data is made up.

## Where each thing lives
- Section sky colours (dark and light): `SKY` in app.js, 6 values: deep, mid, glow, glow, action light, action deep.
- 3D icons (original SVG): art.js, `obj(kind)`. Port as one Svelte component. Keep gradient ids unique.
- Text colours, glass, edges, shadows: top of app.css. Font stays Tajawal (bundled).

## Motion (transform and opacity only)
- Background cross-fade 0.9s. Nav pill slides 0.45s cubic-bezier(.3,1.35,.5,1).
- Entrance: rise 0.6s, 70ms stagger. Card hover lift and sheen. Big icons float 5.5s.
- Scan: two rotating arcs, breathing icon, percentage, path ticker, step chips, progress ring on the nav item.
- Clean: particles pulled inward; on finish a star burst. Numbers count up 1.1s.
- Particles run only while alive. Pause when the window is hidden. Respect Reduce Motion.
- Drive progress from the real scan steps, not the prototype's timer.

## Keep
All current functions, confirmations, safety rules and backend. Only the interface changes.
History (removal log) becomes its own nav tab, out of Settings, with filters, search, day groups, 7-day chart, Restore, Export. All from the existing LogEntry fields.

## Screens not drawn: apply the same language
- Welcome and permission: home sky, hero with big icon, glass panel for steps, round action.
- Confirm dialog: glass panel over a dimmed sky; danger action in the privacy pink.
- Settings: glass panels on the tools sky; opened from a gear beside the language and theme buttons. Menu bar, protected folders, safety stay.
- Uninstaller (app list plus files), similar images, startup items, maintenance, app permissions, privacy items, updates, snapshots: the review layout (glass side panel plus list panel) in the section's sky.
- Screen cleaning stays plain black.
- Empty, failed and "no Full Disk Access" states: section icon, one line, one button.
- Space: bubbles sized from real folder sizes (circle packing, or the fixed spots scaled), click drills in with breadcrumbs, protected folders show a lock and cannot be ticked. Keep multi-select, Show in Finder and Move to Trash.
- Window is 1200x780, minimum 1100x720: make layouts fluid, not the prototype's fixed scale.
