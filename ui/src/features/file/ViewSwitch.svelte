<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getTranslate } from '../../app/context.ts';
  import type { Mode } from '../../domain/view.ts';

  /** 見せ方を切り替える。選べるものが 1 つなら、何も出さない。children は、左に置く操作。 */
  let { modes, mode, onChange, children }: { modes: Mode[]; mode: Mode; onChange: (mode: Mode) => void; children?: Snippet } = $props();
  const t = getTranslate();
  const labels = $derived({ rich: t('view-rich'), source: t('view-source'), both: t('view-both'), view: t('view-view') });
  /** 並べる順。初めの見せ方が何でも、同じ所にあるように */
  const ORDER: Mode[] = ['rich', 'source', 'both', 'view'];
</script>

{#if modes.length > 1}
  <div class="bar">
    <div class="tools">{@render children?.()}</div>
    <div role="radiogroup" aria-label={t('view-modes')}>
      {#each ORDER.filter((one) => modes.includes(one)) as one (one)}
        <!-- 押しても、使っていた所からキーボードを奪わない -->
        <button type="button" role="radio" aria-checked={one === mode} onpointerdowncapture={(event) => event.preventDefault()} onclick={() => onChange(one)}>{labels[one]}</button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-1) var(--space-2);
    border-block-end: 1px solid var(--line);
  }

  /* 狭いときは、横に送れる。切り替えのほうは、縮めない */
  .tools {
    display: flex;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  [role='radiogroup'] {
    display: flex;
    flex: none;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    overflow: hidden;
  }

  button {
    padding: 2px var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
    white-space: nowrap;
  }

  button:hover {
    color: var(--fg);
  }

  [aria-checked='true'] {
    background: var(--raised);
    color: var(--fg);
  }
</style>
