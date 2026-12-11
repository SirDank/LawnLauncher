export type RovingOrientation = "horizontal" | "vertical" | "both";

/**
 * Computes the next item index for WAI-ARIA roving tabindex widgets
 * (`role="tablist"` and `role="radiogroup"`). Returns `null` when the key
 * does not move focus.
 */
export function getNextRovingIndex(
  currentIndex: number,
  count: number,
  key: string,
  orientation: RovingOrientation = "horizontal"
): number | null {
  if (count <= 0) return null;
  const safeIndex = ((currentIndex % count) + count) % count;

  const allowHorizontal = orientation === "horizontal" || orientation === "both";
  const allowVertical = orientation === "vertical" || orientation === "both";

  if ((allowHorizontal && key === "ArrowRight") || (allowVertical && key === "ArrowDown")) {
    return (safeIndex + 1) % count;
  }
  if ((allowHorizontal && key === "ArrowLeft") || (allowVertical && key === "ArrowUp")) {
    return (safeIndex - 1 + count) % count;
  }
  if (key === "Home") {
    return 0;
  }
  if (key === "End") {
    return count - 1;
  }
  return null;
}

/**
 * Handles arrow/Home/End navigation across interactive sibling elements inside a
 * `tablist` or `radiogroup` container, updating selection and shifting focus.
 */
export function handleRovingKeydown<T>(
  event: KeyboardEvent,
  currentIndex: number,
  items: readonly T[],
  onSelect: (item: T) => void,
  orientation: RovingOrientation = "horizontal"
): void {
  const nextIndex = getNextRovingIndex(currentIndex, items.length, event.key, orientation);
  if (nextIndex === null || nextIndex === currentIndex) return;

  event.preventDefault();
  onSelect(items[nextIndex]);

  const currentEl = event.currentTarget as HTMLElement | null;
  const container = currentEl?.parentElement;
  if (!container) return;
  let controls = container.querySelectorAll<HTMLElement>(
    ':scope > [role="tab"], :scope > [role="radio"]'
  );
  if (controls.length === 0) {
    controls = container.querySelectorAll<HTMLElement>('[role="tab"], [role="radio"]');
  }
  controls[nextIndex]?.focus();
}

const FOCUSABLE_SELECTOR =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * Keeps keyboard `Tab` / `Shift+Tab` focus cycling strictly inside an open modal dialog.
 */
export function trapFocusKeydown(event: KeyboardEvent, container: HTMLElement | null): void {
  if (event.key !== "Tab" || !container) return;

  const focusables = Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (el) => el.getClientRects().length > 0 && !el.hasAttribute("aria-hidden")
  );
  if (focusables.length === 0) {
    event.preventDefault();
    container.focus();
    return;
  }

  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  const active = document.activeElement as HTMLElement | null;

  if (event.shiftKey) {
    if (!active || active === first || !container.contains(active)) {
      event.preventDefault();
      last.focus();
    }
  } else if (!active || active === last || !container.contains(active)) {
    event.preventDefault();
    first.focus();
  }
}
