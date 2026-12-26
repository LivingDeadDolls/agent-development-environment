<script lang="ts">
  import { getTranslate } from '../../../app/context.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import type { Gap } from '../../../domain/patch.ts';

  /** 隠れている、変わっていない行。押すと開く。多ければ、上と下から少しずつも開ける。sealed なら、大きすぎて開けない。 */
  let { gap, row, sealed, onOpen }: { gap: Gap; row: number; sealed: boolean; onOpen: (gap: Gap, from: number, to: number) => void } = $props();
  const t = getTranslate();
  /** 1 回に開く行の数 */
  const STEP = 20;
  const last = $derived(gap.count === null ? Infinity : gap.new + gap.count - 1);
  const long = $derived(!sealed && (gap.count === null || gap.count > STEP));
</script>

<div class="gap" data-row={row}>
  <!-- すぐ上の続き、すぐ下の手前 -->
  {#if long && gap.new > 1}<IconButton icon="arrow-down" size={12} label={t('diff-gap-below', { count: STEP })} onclick={() => onOpen(gap, gap.new, gap.new + STEP - 1)} />{/if}
  {#if long && gap.count !== null}<IconButton icon="arrow-up" size={12} label={t('diff-gap-above', { count: STEP })} onclick={() => onOpen(gap, last - STEP + 1, last)} />{/if}
  <button type="button" disabled={sealed} onclick={() => onOpen(gap, gap.new, last)}>{sealed ? t('diff-gap-sealed') : gap.count === null ? t('diff-gap-rest') : t('diff-gap', { count: gap.count })}</button>
  <span>{gap.title}</span>
</div>

<style>
  .gap {
    display: flex;
    gap: 2px;
    align-items: center;
    min-height: 24px;
    padding-inline: var(--space-1);
    background: color-mix(in srgb, var(--raised) 60%, transparent);
    color: var(--muted);
    font-family: -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;
    font-size: var(--text-s);
    user-select: none;
  }

  button {
    flex: none;
    height: 20px;
    padding-inline: var(--space-1);
    border-radius: var(--radius-s);
  }

  button:hover:enabled {
    background: var(--raised);
    color: var(--fg);
  }

  span {
    overflow: hidden;
    flex: 1;
    padding-inline-start: var(--space-2);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
