<script lang="ts">
  import { untrack } from 'svelte';
  import { getFiles, getFormat, getTranslate } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import { baseName } from '../../../domain/document.ts';
  import { inside, viewUrl } from '../../../domain/view.ts';
  import Frame from './Frame.svelte';
  import type { ViewProps } from './props.ts';
  import Unshown from './Unshown.svelte';

  /** 電子書籍（EPUB）。章ごとに、本の中のページをそのまま見せる。スクリプトは動かさない（終わらないものがあると、画面全体が固まる）。 */
  let { task, file, url, focused }: ViewProps = $props();
  const t = getTranslate();
  const format = getFormat();
  const { port } = getFiles();
  /** 見ている章。別のタブに移っても、覚えておく */
  let at = $state(untrack(() => (typeof file.kept === 'number' ? file.kept : 0)));
  $effect(() => {
    file.kept = at;
  });
  const read = $derived((void url, port.chapters(task, file.path)));
  const reason = (e: unknown) => format(toMessage(e).key, toMessage(e).args);
</script>

{#await read then chapters}
  {#if chapters.length}
    <div class="book">
      <div class="tools">
        <IconButton icon="chevron-left" label={t('book-before')} disabled={at === 0} onclick={() => at--} />
        <span role="status">{t('book-place', { at: at + 1, all: chapters.length })}</span>
        <IconButton icon="chevron-right" label={t('book-after')} disabled={at >= chapters.length - 1} onclick={() => at++} />
      </div>
      <Frame src={viewUrl(task, inside(file.path, chapters[Math.min(at, chapters.length - 1)]), file.document?.version ?? '')} label={baseName(file.path)} {focused} />
    </div>
  {:else}
    <Unshown {task} path={file.path} reason={t('error-view-archive')} />
  {/if}
{:catch e}
  <Unshown {task} path={file.path} reason={reason(e)} />
{/await}

<style>
  .book {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .tools {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    justify-content: center;
    padding: var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }
</style>
