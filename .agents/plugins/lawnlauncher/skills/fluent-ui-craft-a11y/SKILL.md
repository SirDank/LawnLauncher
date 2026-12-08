---
name: fluent-ui-craft-a11y
description: >-
  Windows 11 Fluent 2 Mica design craft, anti-slop restraint, plain human copy,
  Svelte 5 component ergonomics, WAI-ARIA keyboard accessibility, and Playwright
  visual verification standards for LawnLauncher. Use when building, refactoring,
  or polishing Svelte views, CSS tokens, modals, or desktop layouts.
---

# LawnLauncher Fluent 2 UI Craft & Accessibility

Distilled UI engineering standards tailored to LawnLauncher's Windows 11 Mica + Fluent 2 + Svelte 5 + Tailwind CSS v4 shell.

## 1. Visual Hierarchy & Fluent 2 Tokens (`apps/desktop/src/app.css`)
- **60–30–10 discipline & single primary CTA**: Neutral Mica canvas (`--bg-base`), layered panels (`--bg-panel`) and cards (`--bg-card`, `.surface-card`), with Lawn Green (or live Windows System accent via `theme://changed`) reserved strictly for the ONE dominant primary action per screen and active navigation/selection indicators. Secondary in-panel actions use `.fluent-btn`, never competing solid accent fills.
- **Mica transparency invariant**: Keep `:root[data-tauri="true"]` transparent so Windows 11 Mica shows through without occlusion.
- **Nested radius & elevation math**: Cards use `--radius-card` (`8px`), controls/buttons/inputs use `--radius-control` (`6px`), and inner segmented tabs/checkboxes use `--radius-inner` (`4px`). Dark cards carry a subtle `inset 0 1px 0 rgb(255 255 255 / 4.5%)` top highlight; controls carry WinUI 3 bottom-bevel borders (`--border-control-bottom`).
- **Browser surface polish**: Theme `::selection`, `caret-color`, thin scrollbars, `<select>` chevrons (`.fluent-select`), custom checkboxes (`.fluent-checkbox`), and keycaps (`.fluent-kbd`) instead of leaving raw browser defaults.
- **Typography**: Use native `Segoe UI Variable` and `Cascadia Mono` exclusively — **zero external webfonts**. Apply `.tabular` (`font-variant-numeric: tabular-nums`) to counts, sizes, ports, PIDs, and durations, `text-wrap: balance` on headings, and subtle optical dark-mode letter-spacing.
- **Anti-slop layout restraint**:
  - Never stack redundant page subtitles or double-headers repeating the active mode/preset.
  - Never nest bordered callout boxes inside cards — separate subsections with whitespace and `border-t` hairlines.
  - Keep sidebar footer utility links (`Discord`, `Buy Me a Coffee`) as quiet borderless ghost links.
  - Use fixed column widths for list indices (`w-6 text-right`) so row titles align vertically, use Windows 11 right-aligned setting rows in `SettingsView`, and use balanced 2-column desktop grids in `DiagnosticsView` instead of vertical towers of boxes.
  - Zero static pill clutter, zero raw SHA-256 footers on mod rows, and `.scroll-stable` (`scrollbar-gutter: stable`) on scrollable panes.

## 2. Plain Human Copy
- Write direct, concise PC-utility copy with zero filler or marketing fluff.
- Use real typographic ellipsis (`…`, never `...`) on loading states and placeholders.
- Provide actionable empty states (e.g., `"Reset filters"` button when mod search/filter yields zero rows).

## 3. Component Modularity (`apps/desktop/src/components/`)
- Keep views focused and composable (split mode panels into single-purpose components under `components/play/` rather than duplicating forms).
- Use Svelte 5 runes (`$state`, `$derived`, `$effect`, `$props`) and always return cleanup callbacks from `$effect` listeners.
- Keep `ModsView` preset selection (`editingProfileId`) decoupled from `PlayView`'s active mode.

## 4. WAI-ARIA & Keyboard Accessibility (`apps/desktop/src/lib/a11y.ts`)
- **Roving tabindex**: Every `role="tablist"` and `role="radiogroup"` (Launch modes, Official EA variants, Local/Direct IP targets, Mod presets, Mod tier filters, Log tabs, Theme & Accent selectors) MUST set `tabindex={selected ? 0 : -1}` and wire `handleRovingKeydown` for `ArrowLeft` / `ArrowRight` / `Home` / `End`.
- **Keyboard-only focus rings**: Rely on global `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }` — never strip focus outlines.
- **Focus-managed dialogs (`GuardrailModal.svelte`)**: Move focus into the dialog on open, restore focus on close, dismiss on `Escape` and backdrop click, contain overscroll (`overscroll-contain`), and label with `aria-labelledby`.
- **Live feedback & reduced motion**: Annotate progress bars with `role="progressbar"`, toasts with `role="status"` + `aria-live="polite"`, and honor `@media (prefers-reduced-motion: reduce)` globally.
- **Power-user shortcuts**: Support `/` and `Ctrl+F` on Mods to focus the filter input while keeping desktop reload/print shortcuts (`Ctrl+R`, `Ctrl+P`, `F5`) suppressed.

## 5. Visual Verification Loop
- Verify changes in headless Chromium (Playwright) at desktop width (`1440x900`) across Play (all 4 modes), Mods (incl. empty state & opt-in modal), Diagnostics, and Settings in both **Dark** and **Light** themes.
- Confirm zero console errors, zero horizontal overflow, clean contrast on both themes, and accurate active version display.
