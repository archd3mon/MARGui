# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users
- **Primary (portfolio visitors):** Recruiters and engineers spending roughly a minute evaluating the project on desktop or phone. They need an immediate, legible route answer and a quick way to verify engineering credibility without technical jargon crowding the planner.
- **Secondary (Pune commuters):** Riders on a phone planning walk, PMPML bus, and Pune Metro trips across Pune and Pimpri-Chinchwad, including offline or patchy mobile connectivity.

## Product Purpose
Marg Lite is a browser-only multimodal transit route planner for Pune (walking, PMPML bus, and Pune Metro Purple, Aqua, and Pink lines). Success means a visitor gets a clear, trustworthy door-to-door route answer immediately—with map and route leading—and can inspect timing, transfers, and demo disclosures on demand.

## Positioning
Runs the full routing engine, road graph, GTFS timetable, and 40k-place local geocoder inside a Web Worker using WebAssembly with zero backend server, zero external geocoding calls, and offline-capable routing after initial load.

## Operating Context
- Static-hosted progressive web app (`lite/web`), also embedded in portfolio iframes (`?embed=1`).
- Used on desktop browsers (~1440 px) and mobile browsers (~390 px, including one-handed touch and reduced-motion/dark-mode OS settings).
- Map tiles come from OpenStreetMap (network-dependent; routing itself works offline once cached by the service worker).

## Capabilities and Constraints
- **Scope:** `lite/web` only. Routing engine, packer, and data binaries are frozen (except tests verifying non-open Pink Line stations are excluded from routing).
- **Stack:** React 19, TypeScript, Vite, Leaflet 1.9.4, Web Worker + Rust/WASM (`marg_wasm`). No new runtime dependencies without explicit approval.
- **Design tokens:** Preserve `design/tokens.json` palette hexes for lines, fills, and pins, and Inter as the font family (stand-in for SF Pro).
- **Theme:** Support both light and dark modes (`prefers-color-scheme`), with map tiles, attribution, legend, popups, zoom controls, and bottom sheet all matching the active theme. Define WCAG AA text variants separately for light and dark.
- **Disclosures (must stay reachable):** Static GTFS snapshot covers 23 Feb – 22 Aug 2026 (not live; date range ignored during routing). Metro departures are synthesized from a configurable headway constant (default 7 min, 06:00–22:00 IST, labeled as an assumption). Rush-hour slowdown (`1.35×` during `08–11` and `17–20` IST) is off by default.
- **Line 3 (Pink Line) status:** Commercial service started 4 Nov 2026 (17 stations); Balewadi High Street and Balewadi Phata opened 25 Nov 2026 → 19/23 operational. Four stations pending CMRS clearance (`Baner Gaon`, `Baner Pashan Link Road`, `Bhosale Nagar (RBI)`, `Shivajinagar (Line 3)`) must never be boarded, alighted, or transferred at, and must be visually marked "not yet open" with a legend entry.
- **Performance & size budgets:** WASM linear memory `< 64 MB` (measured 13.4 MB), initial download excl. map tiles `< 7 MB` gzip-9 (measured 2.32 MB), WASM binary `< 400 KB` gzip-9 (measured 82.4 KB), throttled 4G+4× CPU TTI `< 5 s` (measured 2.3–3.0 s), cross-city route query `< 300 ms` (measured 74–102 ms).

## Brand Commitments
- **Name:** Marg Lite (Pune Transit Planner).
- **Official line colors:** Purple Line (`#AF52DE`), Aqua Line (`#1ABC9C`), Pink Line (`#E91E63`), Bus (`#007AFF`), Walk (`#8E8E93`).
- **Voice:** Clear, direct commuter language in the main UI; engineering/WASM details tucked into an "About this demo" panel plus one compact engine-stats line.
- **Attribution:** OpenStreetMap and Leaflet attribution must always remain visible and unclipped on desktop and mobile.

## Evidence on Hand
- Static transit data in `lite/web/public/data/` (`meta.json`, content-hashed `.bin` files, `metro_overlay.json`).
- Pink Line source definition: `lite/data/pink_line.json` (verified against `punerimetro.in` and Nov–Dec 2026 reports).
- Golden comparison report: `lite/docs/GOLDEN_COMPARISON.md` and `lite/docs/ui_verify_report.json`.
- Before screenshots (light & dark, 390 px & 1440 px): `lite/docs/screenshots/before/`.

## Product Principles
- **Map and route answer first:** Operate like a crisp transit utility, never a marketing landing page.
- **Honest transit truth:** Never fake live data; clearly label scheduled times, headway assumptions, wait gaps, late-night delays, and unopened stations.
- **Zero-jargon primary path:** Keep commuter language upfront and technical details one click away.
- **Equal theme craft:** Both light and dark modes maintain legible contrast, distinct metro lines, and cohesive map chrome.

## Accessibility & Inclusion
- WCAG AA contrast (≥ 4.5:1 normal text and placeholders, ≥ 3:1 large text and non-text UI indicators) verified separately in light and dark modes.
- Visible `:focus-visible` keyboard focus indicators never obscured by sticky headers, overlays, or the bottom sheet (`scroll-padding`).
- Touch targets ≥ 44×44 px with adequate spacing; single-pointer/keyboard alternatives for dragging the mobile bottom sheet.
- Respect `prefers-reduced-motion` while preserving clear state transitions.
- Never use color alone to distinguish lines, status, or leg types.
