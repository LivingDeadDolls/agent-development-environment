<script lang="ts">
  import type { Tone } from '../domain/plugin.ts';

  /** 名前の後ろに出す、短い文字（使っているアカウントの名前など）。 */
  let { text, tone = null }: { text: string; tone?: Tone | null } = $props();
</script>

<span class={tone}>{text}</span>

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

  .done {
    color: var(--done);
  }

  .warning {
    color: var(--warn);
  }

  .error {
    color: var(--err);
  }
</style>
