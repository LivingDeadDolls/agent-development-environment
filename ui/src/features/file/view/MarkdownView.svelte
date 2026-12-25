<script lang="ts">
  import { getHost, getTranslate, getWorkspace, getFiles } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import CodeText from '../../../components/CodeText.svelte';
  import Dialog from '../../../components/Dialog.svelte';
  import Markdown from '../../../components/Markdown.svelte';
  import { folderOf } from '../../../domain/document.ts';
  import { linkedPath } from '../../../domain/files.ts';
  import { html } from '../../../domain/markdown-html.ts';
  import { parseFile } from '../../../domain/markdown.ts';
  import { viewUrl } from '../../../domain/view.ts';
  import DiagramText from './DiagramText.svelte';
  import { liveText } from './live-text.svelte.ts';
  import MathText from './MathText.svelte';
  import type { ViewProps } from './props.ts';

  /** Markdown の見た目。横に並べているときは、カーソルのある所へ送る。 */
  let { task, file, line }: ViewProps = $props();
  const t = getTranslate();
  const host = getHost();
  const workspace = getWorkspace();
  const { port } = getFiles();
  const live = liveText(() => file);
  const blocks = $derived(parseFile(live.text, html));
  let box: HTMLDivElement;
  $effect(() => {
    void blocks;
    if (!line) return;
    const at = [...box.querySelectorAll<HTMLElement>('[data-line]')].findLast((one) => Number(one.dataset.line) <= line);
    // 見えていれば、動かさない
    at?.scrollIntoView({ block: 'nearest' });
  });

  /** 開いてよいかを聞いている、外のリンク */
  let link = $state<string | null>(null);
  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  const pathOf = (href: string) => linkedPath(folderOf(file.path), href);
  function follow(href: string) {
    if (/^(https?|mailto):/i.test(href)) return void (link = href);
    if (href.startsWith('#')) {
      const wanted = decodeURIComponent(href.slice(1)).toLowerCase();
      const slug = (one: HTMLElement) => one.textContent!.trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, '').replace(/\s/g, '-');
      return void [...box.querySelectorAll<HTMLElement>('[role="heading"]')].find((one) => slug(one) === wanted)?.scrollIntoView();
    }
    const path = pathOf(href);
    if (path !== null) void port.show(task, path, { line: Number(/^L(\d+)/.exec(href.split('#')[1] ?? '')?.[1] ?? 0), column: 0 }, false).catch(fail);
  }
  const open = async (url: string) => (await port.openLink(url).catch(fail), null);
</script>

<div bind:this={box} class="page">
  <Markdown {blocks} copy={t('chat-copy')} onLink={follow} onCopy={host.copy}>
    {#snippet image(href, text, width)}
      {#if pathOf(href) !== null}<img src={viewUrl(task, pathOf(href)!, '')} alt={text} {width} draggable="false" />{:else}<button type="button" class="outside" onclick={() => follow(href)}>{text || href}</button>{/if}
    {/snippet}
    {#snippet code(lang, text)}<CodeText {lang} {text} />{/snippet}
    {#snippet diagram(text)}<DiagramText {text} inline />{/snippet}
    {#snippet math(text, display)}<MathText {text} {display} />{/snippet}
  </Markdown>
</div>
{#if link}
  <Dialog title={t('link-open-title')} submit={t('link-open')} cancel={t('dialog-cancel')} run={() => open(link!)} onClose={() => (link = null)}><p>{link}</p></Dialog>
{/if}

<style>
  .page {
    flex: 1;
    overflow: auto;
    box-sizing: border-box;
    min-width: 0;
    padding: var(--space-4) max(var(--space-5), calc(50% - 400px));
    font-size: var(--text-xl);
  }

  img {
    max-width: 100%;
    vertical-align: middle;
  }

  .outside {
    color: var(--done);
    text-decoration: underline;
  }

  p {
    margin: 0;
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
