<script lang="ts">
  import { untrack } from 'svelte';
  import { getTranslate } from '../../../app/context.ts';
  import type { DiffView, FileDiff } from '../../../app/diffs.svelte.ts';
  import type { Picture } from '../../../domain/patch.ts';

  /** 画像の、前と後。差分が読み直されたら、読み直す。 */
  let { view, diff }: { view: DiffView; diff: FileDiff } = $props();
  const t = getTranslate();
  /** 読み終えるまで null */
  let sides = $state.raw<(Picture | null)[] | null>(null);
  const shown = $derived((sides ?? []).flatMap((one, i) => (one ? [{ ...one, side: i ? t('diff-after') : t('diff-before') }] : [])));
  $effect(() => {
    void diff.patch;
    let current = true;
    void untrack(() => view.pictures(diff)).then((found) => current && (sides = found));
    return () => (current = false);
  });
</script>

{#if shown.length}
  <div>
    {#each shown as { url, side, width, height } (side)}
      <figure>
        <img src={url} alt={side} draggable="false" />
        <figcaption>{t('diff-picture', { side, width, height })}</figcaption>
      </figure>
    {/each}
  </div>
{:else if sides}
  <p>{t('diff-binary')}</p>
{/if}

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
    padding: var(--space-3);
  }

  figure {
    flex: 1 1 200px;
    min-width: 0;
    margin: 0;
  }

  /* 透明な所が分かるように、市松模様を敷く */
  img {
    display: block;
    max-width: 100%;
    max-height: 480px;
    border: 1px solid var(--line);
    background: repeating-conic-gradient(var(--raised) 0 25%, var(--panel) 0 50%) 0 0 / 16px 16px;
  }

  figcaption {
    margin-block-start: var(--space-1);
  }

  figcaption,
  p {
    color: var(--muted);
    font-family: -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;
    font-size: var(--text-s);
  }

  p {
    margin: 0;
    padding: var(--space-2) var(--space-3);
  }
</style>
