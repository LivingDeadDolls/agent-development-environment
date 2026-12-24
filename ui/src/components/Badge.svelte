<script lang="ts">
  /** 名前の後ろに出す、短い文字（使っているアカウントの名前など）。 */
  let { text }: { text: string } = $props();
</script>

<span>{text}</span>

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
</style>
