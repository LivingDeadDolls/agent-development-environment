<script lang="ts">
  import { getHost, getTranslate } from '../../../app/context.ts';
  import CodeText from '../../../components/CodeText.svelte';
  import Markdown from '../../../components/Markdown.svelte';
  import { html } from '../../../domain/markdown-html.ts';
  import { parseFile } from '../../../domain/markdown.ts';
  import { parseNotebook } from '../../../domain/notebook.ts';
  import DiagramText from './DiagramText.svelte';
  import { liveText } from './live-text.svelte.ts';
  import MathText from './MathText.svelte';
  import type { ViewProps } from './props.ts';

  /** ノートブック（.ipynb）を見る。動かすことは、できない。 */
  let { file }: ViewProps = $props();
  const t = getTranslate();
  const { copy } = getHost();
  const live = liveText(() => file);
  const notebook = $derived(parseNotebook(live.text));
</script>

<div class="page">
  {#if notebook}
    {#each notebook.cells as cell, i (i)}
      <section class={cell.type}>
        {#if cell.type === 'markdown'}
          <Markdown blocks={parseFile(cell.text, html)} copy={t('chat-copy')} onLink={() => {}} onCopy={copy}>
            {#snippet code(lang, text)}<CodeText {lang} {text} />{/snippet}
            {#snippet diagram(text)}<DiagramText {text} inline />{/snippet}
            {#snippet math(text, display)}<MathText {text} {display} />{/snippet}
          </Markdown>
        {:else}
          <span class="count">{cell.count ?? ''}</span>
          <pre><CodeText lang={cell.type === 'code' ? notebook.lang : ''} text={cell.text} /></pre>
        {/if}
        {#each cell.outputs as output, j (j)}
          <div class="output">
            {#if output.type === 'image'}
              <img src={output.url} alt={t('notebook-output')} draggable="false" />
            {:else if output.type === 'html'}
              <Markdown blocks={html.blocks(output.text).map((block) => ({ block, line: 0 }))} copy={t('chat-copy')} onLink={() => {}} onCopy={copy} />
            {:else}
              <pre class={{ error: output.type === 'error' }}>{output.text}</pre>
            {/if}
          </div>
        {/each}
      </section>
    {/each}
  {:else}
    <p role="alert">{t('notebook-failed')}</p>
  {/if}
</div>

<style>
  .page {
    flex: 1;
    overflow: auto;
    box-sizing: border-box;
    min-width: 0;
    padding: var(--space-4) max(var(--space-5), calc(50% - 460px));
    font-size: var(--text-l);
  }

  section {
    position: relative;
    margin-block-end: var(--space-4);
    padding-inline-start: var(--space-5);
  }

  .count {
    position: absolute;
    inset-block-start: var(--space-2);
    inset-inline-start: 0;
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  pre {
    overflow-x: auto;
    margin: 0;
    font-family: Menlo, 'Terminal CJK', monospace;
    font-size: var(--text-m);
    line-height: 1.5;
    user-select: text;
  }

  .code > pre,
  .raw > pre {
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  .output {
    overflow-x: auto;
    padding: var(--space-2) var(--space-3);
  }

  .output img {
    max-width: 100%;
    background: var(--paper);
  }

  .error {
    color: var(--err);
  }

  p {
    color: var(--muted);
    text-align: center;
  }
</style>
