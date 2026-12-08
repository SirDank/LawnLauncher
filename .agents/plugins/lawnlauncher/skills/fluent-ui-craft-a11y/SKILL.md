---
name: fluent-ui-craft-a11y
description: >-
  Windows 11 Fluent 2 Mica design craft, Svelte 5 component ergonomics, WAI-ARIA
  keyboard accessibility, and Playwright visual verification standards for
  LawnLauncher. Use when building, refactoring, or polishing Svelte views, CSS
  tokens, modals, or responsive desktop layouts.
---

# LawnLauncher Fluent 2 UI Craft & Accessibility

Distilled UI engineering standards tailored to LawnLauncher's Windows 11 Mica + Fluent 2 + Svelte 5 + Tailwind CSS v4 shell.

## 1. Visual Hierarchy & Fluent 2 Tokens (`apps/desktop/src/app.css`)
- **60–30–10 discipline**: Neutral Mica canvas (`--bg-base`), layered panels (`--bg-panel`) and cards (`--bg-card`, `.surface-card`), with Lawn Green (or live Windows System accent via `theme://changed`) reserved for active states, selected tabs, and primary actions.
- **Mica transparency invariant**: Keep `:root[data-tauri="true"]` transparent so Windows 11 Mica shows through without occlusion.
- **Typography**: Use native `Segoe UI Variable` and `Cascadia Mono` exclusively — **zero external webfonts**. Apply `tabular` (`font-variant-numeric: tabular-nums`) to counts, sizes, ports, PIDs, and durations, and `text-wrap: balance` on view headings.
- **No decorative clutter**: Avoid nested double-bordered cards inside cards (use hairline `border-t` dividers for subsections inside a workbench card), avoid static badge/pill clutter, and never show raw SHA-256 footers on mod rows.
- **Layout stability**: Apply `.scroll-stable` (`scrollbar-gutter: stable`) to scrollable workspaces so tab switches never shift content horizontally.

## 2. Component Modularity (`apps/desktop/src/components/`)
- Keep views focused and composable (split large mode panels into single-purpose components such as `components/play/` rather than duplicating forms across modes).
- Use Svelte 5 runes (`$state`, `$derived`, `$effect`, `$props`) and always return cleanup callbacks from `$effect` listeners.
- Keep `ModsView` preset selection (`editingProfileId`) decoupled from `PlayView`'s active mode.

## 3. WAI-ARIA & Keyboard Accessibility (`apps/desktop/src/lib/a11y.ts`)
- **Roving tabindex**: Every `role="tablist"` and `role="radiogroup"` (Launch modes, Official EA variants, Local/Direct IP targets, Mod tier filters, Log tabs, Theme & Accent selectors) MUST set `tabindex={selected ? 0 : -1}` and wire `handleRovingKeydown` for `ArrowLeft` / `ArrowRight` / `Home` / `End`.
- **Keyboard-only focus rings**: Rely on global `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }` — never strip focus outlines with `focus:outline-none`.
- **Focus-managed dialogs (`GuardrailModal.svelte`)**: Move focus into the dialog on open, restore focus to the triggering element on close, dismiss on `Escape` and backdrop click, and label dialogs with `aria-labelledby`.
- **Live feedback & progress**: Annotate progress bars with `role="progressbar"` (`aria-valuemin`, `aria-valuemax`, `aria-valuenow`) and status toasts with `role="status"` + `aria-live="polite"`.
- **Reduced motion**: Honor `@media (prefers-reduced-motion: reduce)` globally in `app.css`.
- **Power-user shortcuts**: Support `/` and `Ctrl+F` on Mods to jump directly to the mod filter input while keeping desktop reload/print shortcuts (`Ctrl+R`, `Ctrl+P`, `F5`) suppressed.

## 4. Visual Verification Loop
- Verify changes in headless Chromium (Playwright) at desktop widths (`1440x900`) across Play (all 4 modes), Mods, Diagnostics, and Settings in both **Dark** and **Light** themes.
- Confirm zero console errors, zero horizontal overflow, legible contrast on both themes, and accurate active version badge.
