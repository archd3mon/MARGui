---
name: Marg Lite
description: Serverless Pune transit route planner (walk, PMPML bus, and Pune Metro) with light and dark map themes.
colors:
  bus-blue: "#007AFF"
  bus-blue-dark: "#0A84FF"
  origin-green: "#34C759"
  origin-green-dark: "#30D158"
  warning-orange: "#FF9500"
  warning-orange-dark: "#FF9F0A"
  dest-red: "#FF3B30"
  dest-red-dark: "#FF453A"
  metro-purple: "#AF52DE"
  metro-purple-dark: "#BF5AF2"
  metro-aqua: "#1ABC9C"
  metro-pink: "#E91E63"
  walk-gray: "#8E8E93"
  walk-gray-dark: "#98989D"
  surface-bg: "#F2F2F7"
  surface-card: "#FFFFFF"
  surface-bg-dark: "#000000"
  surface-card-dark: "#1C1C1E"
  label-primary: "#000000"
  label-primary-dark: "#FFFFFF"
  text-secondary-light: "rgba(60,60,67,0.60)"
  text-secondary-dark: "rgba(235,235,245,0.60)"
  separator-light: "rgba(60,60,67,0.14)"
  separator-dark: "rgba(84,84,88,0.45)"
  fill-light: "rgba(118,118,128,0.12)"
  fill-dark: "rgba(118,118,128,0.24)"
typography:
  title3:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, Roboto, sans-serif"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: "25px"
    letterSpacing: "-0.018em"
  headline:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, Roboto, sans-serif"
    fontSize: "17px"
    fontWeight: 600
    lineHeight: "22px"
    letterSpacing: "-0.014em"
  subhead:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, Roboto, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: "20px"
    letterSpacing: "-0.01em"
  footnote:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, Roboto, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: "18px"
    letterSpacing: "-0.006em"
  caption:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, Roboto, sans-serif"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: "16px"
    letterSpacing: "0em"
rounded:
  sm: "10px"
  md: "14px"
  lg: "20px"
  sheet: "28px"
  pill: "999px"
spacing:
  sp-1: "4px"
  sp-2: "8px"
  sp-3: "12px"
  sp-4: "16px"
  sp-5: "20px"
  sp-6: "24px"
  sp-7: "32px"
components:
  button-primary:
    backgroundColor: "{colors.bus-blue}"
    textColor: "#FFFFFF"
    rounded: "{rounded.md}"
    height: "48px"
  route-card:
    backgroundColor: "{colors.surface-card}"
    textColor: "{colors.label-primary}"
    rounded: "{rounded.lg}"
    padding: "12px 16px"
  input-group:
    backgroundColor: "{colors.surface-card}"
    textColor: "{colors.label-primary}"
    rounded: "{rounded.lg}"
    height: "48px"
  pref-chip:
    backgroundColor: "{colors.fill-light}"
    textColor: "{colors.label-primary}"
    rounded: "{rounded.pill}"
    padding: "0 12px"
    height: "44px"
---

# Design System: Marg Lite

## Overview
**Creative North Star: "The Pocket Transit Instrument"**
Marg Lite is a calm, high-clarity civic transit instrument derived from `design/tokens.json`. Neutral grouped surfaces and frosted glass chrome recede behind the live Pune map so the transit network and active route always carry visual priority.

This document captures the incumbent `lite/web` system as audited before polish. The current code exposes light and dark tokens from `design/tokens.json`, paired with Leaflet/OpenStreetMap tiles and official Pune Metro line colors.

**Key Characteristics:**
- Neutral grouped light (`#F2F2F7` / `#FFFFFF`) and dark (`#000000` / `#1C1C1E`) canvases anchored by crisp hairline borders (`0.5px`).
- Official line colors (`#007AFF` Bus, `#AF52DE` Purple, `#1ABC9C` Aqua, `#E91E63` Pink, `#8E8E93` Walk) reserved strictly for transit semantics and primary controls.
- Single bundled sans family (`Inter`) with tight display tracking and clean tabular alignment for clocks and durations.
- Responsive split-pane on desktop (`396px` sidebar + live map) and frosted three-snap bottom sheet (`14% / 50% / 92%`) on mobile.

## Colors
Color encodes transit identity and action state only; neutral surfaces stay strictly achromatic.
### Primary & Transit Modes
- **Transit Blue** (`#007AFF` light / `#0A84FF` dark): Primary action buttons, bus legs, active route borders, and selected preference chips.
- **Purple Line** (`#AF52DE` light / `#BF5AF2` dark): Pune Metro Line 1 corridor and pills. (Incumbent `MapView.tsx` overlay drifts to `#9B59B6`; standardize to `#AF52DE`.)
- **Aqua Line** (`#1ABC9C`): Pune Metro Line 2 corridor and pills.
- **Pink Line** (`#E91E63`): Pune Metro Line 3 corridor and pills.
- **Walk Gray** (`#8E8E93` light / `#98989D` dark): Walking legs and muted controls.
### Status & Pins
- **Origin Green** (`#34C759` light / `#30D158` dark): Origin dot, map pin, and healthy engine status dot.
- **Destination Red** (`#FF3B30` light / `#FF453A` dark): Destination dot, map pin, and error status dot.
- **Warning Orange** (`#FF9500` light / `#FF9F0A` dark): Draft pin, loading dot, and warning banner tint.
### Neutral
- **Canvas** (`#F2F2F7` light / `#000000` dark): Sidebar background and app ground.
- **Card** (`#FFFFFF` light / `#1C1C1E` dark): Grouped input card, route cards, itinerary card, popovers.
- **Glass** (`rgba(255,255,255,0.78)` light / `rgba(28,28,30,0.72)` dark): Topbar, mobile bottom sheet, and embed badge with `30px` backdrop blur.
- **Secondary Text** (`rgba(60,60,67,0.60)` light / `rgba(235,235,245,0.60)` dark): Incumbent metadata color (fails WCAG AA on light surfaces at `3.11–3.44:1`; requires separate AA-safe light and dark text variants during polish).

**The Semantic Line Color Rule.** Reserve Purple, Aqua, Pink, and Transit Blue strictly for their corresponding transit mode or active route action—never decorate unrelated UI chrome with line hues.

## Typography
**Display / Body / Label Fonts:** `Inter` with platform fallbacks (`-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif`), mandated by `design/tokens.json` (stand-in for SF Pro).
### Hierarchy
- **Title 3** (600, `20px` / `25px`, `-0.018em`): Panel headers (`Routes`, itinerary total duration).
- **Headline** (600, `17px` / `22px`, `-0.014em`): Brand wordmark and primary CTA label.
- **Subhead** (400–600, `15px` / `20px`, `-0.01em`): Inputs, suggestions, example trip titles, itinerary leg titles.
- **Footnote** (400–600, `13px` / `18px`, `-0.006em`): Trip metadata, subtitles, itinerary leg details, warning copy.
- **Caption** (400–600, `12px` / `16px`, `0`): Badges, mode pills, engine stats, disclosures.

## Layout
- **Desktop (≥ 768px):** Topbar (`56px`) above a horizontal flex split—fixed `396px` sidebar (`max-width: 42vw`) with right hairline border, and flexible map filling remaining width.
- **Mobile (< 768px):** Full-bleed map behind a frosted bottom sheet snapping to `14%`, `50%`, and `92%` of container height, with a centered grab handle and safe-area bottom inset on the engine-stats footer.
- **Spacing Rhythm:** Base 4px unit (`4, 8, 12, 16, 20, 24, 32px`), `16px` panel padding, `12px` vertical stack gap between cards, `8px` inline control gaps.

## Elevation & Depth
Mostly flat tonal separation with hairlines (`0.5px solid var(--color-separator)`); elevation appears only on floating overlays.
- **Shadow Vocabulary:**
  - `swap-float`: `0 2px 8px rgba(0, 0, 0, 0.08)` (swap button over O/D divider)
  - `sheet-lift`: `0 -8px 28px rgba(0, 0, 0, 0.14)` (mobile bottom sheet over map)
  - `popover-float`: `0 12px 32px rgba(0, 0, 0, 0.16–0.22)` (autocomplete dropdown, dropped-pin popover)
  - `pin-ground`: `0 2px 8px rgba(0, 0, 0, 0.35)` (origin/dest/draft map pins)

## Shapes
Generous nested rounding derived from `design/tokens.json`:
- **Sheet:** `28px` top-left/top-right radius on mobile bottom sheet.
- **Large Cards:** `20px` radius on O/D input container, route cards, itinerary card, dropped-pin popover.
- **Medium Controls:** `14px` radius on inputs, time field, options button, primary CTA, example trip cards, suggestion dropdown.
- **Small Notices:** `10px` radius on hint boxes, warning banners, pin action buttons.
- **Pills & Circles:** `999px` for badges, chips, handle, brand tag; `50%` for swap, back, pin, and leg rail icons.

## Components
- **Topbar:** Frosted `56px` glass header with app icon mark, title, badge, metadata text, and engine status dot.
- **O/D Input Group:** Grouped `20px` card with green/red dots, two `48px` borderless text inputs, circular `44px` swap button, `44px` clear buttons, and floating autocomplete listbox.
- **Primary Button (`Find routes`):** Full-width `48px` Transit Blue rounded rectangle (`14px`); currently uses `opacity: 0.45` when disabled (flagged for replacement).
- **Example Trip Buttons:** White/dark cards (`14px` radius) with title, subtitle, and right-aligned blue tag.
- **Route Card:** Full-width clickable card (`20px` radius, `1.5px` border turning Transit Blue when selected), badge pill, bold duration (`22px`), mode pills, and metadata row.
- **Itinerary Rail:** Vertical timeline inside a card with `28px` colored mode circles, `3px` vertical line bars, duration, stop endpoints, and schedule notes.
- **Map View:** Leaflet map with OSM tiles, Pune Metro Purple/Aqua/Pink overlay polylines and station circles, route leg polylines (dashed for walk), origin/dest/draft divIcon pins, zoom control (top-right), and attribution.

## Do's and Don'ts
### Do:
- **Do** use tokens from `design/tokens.json` (`--sp-*`, `--r-*`, `--color-*`, `--motion-*`) across all components.
- **Do** keep Leaflet and OpenStreetMap attribution fully visible and unclipped on both desktop and mobile.
- **Do** maintain ≥ 44px touch targets on interactive controls and ≥ 4.5:1 contrast separately in light and dark modes.
- **Do** label schedule-based transit clearly and never imply live tracking.
### Don't:
- **Don't** use SF Pro or external Apple assets; keep bundled `Inter`.
- **Don't** add runtime dependencies without approval.
- **Don't** tint the entire map canvas when darkening tiles in dark mode—filter only the tile pane so route lines, pins, and markers retain true official colors.
- **Don't** rely on color alone to communicate transit line, route differences, or open/closed station status.
