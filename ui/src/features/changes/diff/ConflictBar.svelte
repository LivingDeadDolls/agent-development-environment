<script lang="ts">
  import { takeLabels } from '../../../app/change-label.ts';
  import { getTranslate } from '../../../app/context.ts';
  import Button from '../../../components/Button.svelte';
  import type { Conflict } from '../../../domain/changes.ts';

  /** ぶつかった 1 か所の上に出す、どちらの行にするかのボタン。分かれる前の行も見られる。rebasing は、リベースの途中か。 */
  let { conflict, rebasing, disabled, onTake }: { conflict: Conflict; rebasing: boolean; disabled: boolean; onTake: (take: 'ours' | 'theirs' | 'both') => void } = $props();
  const t = getTranslate();
  const labels = $derived(takeLabels(t, rebasing));
  let open = $state(false);
</script>

<div class="conflict" data-hold role="group" aria-label={t('conflict-at', { line: conflict.line })}>
  <div>
    <Button label={labels.ours} size="small" {disabled} onclick={() => onTake('ours')} />
    <Button label={labels.theirs} size="small" {disabled} onclick={() => onTake('theirs')} />
    <Button label={t('change-take-both')} size="small" {disabled} onclick={() => onTake('both')} />
    {#if conflict.base}<Button label={t('conflict-base')} size="small" aria-expanded={open} onclick={() => (open = !open)} />{/if}
  </div>
  {#if open && conflict.base}<pre>{conflict.base.length ? conflict.base.join('\n') : t('conflict-base-none')}</pre>{/if}
</div>

<style>
  .conflict {
    position: sticky;
    left: 0;
    box-sizing: border-box;
    width: 100cqi;
    padding: var(--space-1) var(--space-2);
    border-block-start: 1px solid var(--warn);
    background: var(--panel);
    font-family: -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;
  }

  .conflict > div {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  pre {
    overflow-x: auto;
    margin: var(--space-1) 0 0;
    padding: var(--space-1) var(--space-2);
    border-inline-start: 2px solid var(--line);
    color: var(--muted);
    font-family: Menlo, 'Terminal CJK', monospace;
    font-size: var(--text-m);
  }
</style>
