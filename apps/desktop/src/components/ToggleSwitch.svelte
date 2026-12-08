<script lang="ts">
  interface Props {
    checked: boolean;
    label: string;
    disabled?: boolean;
    interactive?: boolean;
    title?: string;
    className?: string;
    ontoggle: () => void;
  }

  let {
    checked,
    label,
    disabled = false,
    interactive = true,
    title,
    className = "",
    ontoggle
  }: Props = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  {title}
  onclick={ontoggle}
  class="relative inline-flex h-[20px] w-[38px] shrink-0 items-center rounded-full border transition-colors disabled:opacity-50 {checked
    ? 'cursor-pointer border-[var(--accent)] bg-[var(--accent)]'
    : interactive
      ? 'cursor-pointer border-[var(--border-strong)] bg-[var(--bg-panel)]'
      : 'cursor-not-allowed border-[var(--border-control)] bg-[var(--bg-panel)] opacity-45'} {className}"
>
  <span
    class="inline-block h-[14px] w-[14px] rounded-full transition-transform {checked
      ? 'translate-x-[20px] bg-[var(--accent-fg)]'
      : 'translate-x-[2px] bg-[var(--fg-secondary)]'}"
  ></span>
</button>
