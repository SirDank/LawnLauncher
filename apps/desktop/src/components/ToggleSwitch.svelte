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
  class="group relative inline-flex h-5 w-10 shrink-0 items-center rounded-full border transition-[background-color,border-color,opacity] duration-150 disabled:opacity-45 {checked
    ? 'cursor-pointer border-[var(--accent)] bg-[var(--accent)]'
    : interactive
      ? 'cursor-pointer border-[var(--border-strong)] bg-[var(--bg-field)] hover:border-[var(--fg-secondary)]'
      : 'cursor-not-allowed border-[var(--border-control)] bg-[var(--bg-field)] opacity-45'} {className}"
>
  <span
    class="inline-block h-3 w-3 rounded-full transition-transform duration-150 ease-[cubic-bezier(0.16,1,0.3,1)] group-hover:scale-110 group-active:scale-95 {checked
      ? 'translate-x-[22px] bg-[var(--accent-fg)]'
      : 'translate-x-[3px] bg-[var(--fg-secondary)]'}"
  ></span>
</button>
