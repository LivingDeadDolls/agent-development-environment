<script lang="ts">
  /** 名前の後ろに出す、短い文字（使っているアカウントの名前など）。strong は、今使っているものの印。 */
  let { text, strong = false }: { text: string; strong?: boolean } = $props();
</script>

<span class={{ strong }}>{text}</span>

<style>
  span {
    overflow: hidden;
    flex: none;
    max-width: 96px;
    padding-inline: var(--space-1);
    border-radius: var(--radius-s);
    background: color-mix(in srgb, var(--fg) 10%, transparent);
    color: var(--muted);
    font-size: var(--text-xs);
    line-height: 1.5;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .strong {
    background: color-mix(in srgb, var(--focus) 18%, transparent);
    color: var(--focus);
  }
</style>
