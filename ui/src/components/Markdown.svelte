<script lang="ts">
  import type { Snippet } from 'svelte';
  import { disguised, parseMarkdown, textOf, type Block, type Inline } from '../domain/markdown.ts';
  import CopyButton from './CopyButton.svelte';

  /**
   * 外（エージェントなど）から来た Markdown。中に書かれた HTML は動かない（domain/markdown.ts）。
   * リンクは、押すと onLink に渡すだけで、ここでは開かない。copy は、コードを写すボタンの名前。
   */
  interface Props {
    /** 読んだものを直に渡すときは、blocks */
    text?: string;
    /** line は、始まる行。要素の data-line に付ける */
    blocks?: { block: Block; line: number }[];
    /** 画像の出し方。無ければ、リンクにする。link は、そのリンク（見せられないものに使う） */
    image?: Snippet<[href: string, text: string, width: number | null, link: Snippet]>;
    /** コードの中身の出し方（色分けや図）。無ければ、文字のまま */
    code?: Snippet<[lang: string, text: string]>;
    /** Mermaid の図の出し方。無ければ、コードとして出す */
    diagram?: Snippet<[text: string]>;
    /** 数式（TeX）の出し方。display は、1 行を使う大きなもの。無ければ、コードとして出す */
    math?: Snippet<[text: string, display: boolean]>;
    copy: string;
    onLink: (href: string) => void;
    onCopy: (text: string) => void;
  }
  let { text = '', blocks: given, image, code: drawn, diagram, math, copy, onLink, onCopy }: Props = $props();
  const parsed = $derived(given ? [] : parseMarkdown(text));

  function follow(event: MouseEvent, href: string) {
    event.preventDefault();
    if (event.button === 0) onLink(href);
  }
</script>

{#snippet link(href: string, of: Inline[])}
  {const place = $derived(disguised(href, textOf(of)))}<a {href} draggable="false" data-tooltip={href} onclick={(event) => follow(event, href)} onauxclick={(event) => follow(event, href)}>{@render inlines(of)}</a>{#if place}<span class="place">({place})</span>{/if}
{/snippet}

{#snippet inlines(all: Inline[])}
  {#each all as one, i (i)}{#if one.type === 'text'}{one.text}{:else if one.type === 'code'}<code>{one.text}</code>{:else if one.type === 'break'}<br />{:else if one.type === 'link'}{@render link(one.href, one.of)}{:else if one.type === 'image'}{#snippet plain()}{@render link(one.href, [{ type: 'text', text: one.text || one.href }])}{/snippet}{#if image}{@render image(one.href, one.text, one.width, plain)}{:else}{@render plain()}{/if}{:else if one.type === 'math'}{#if math}{@render math(one.text, false)}{:else}<code>{one.text}</code>{/if}{:else if one.type === 'strong'}<strong>{@render inlines(one.of)}</strong>{:else if one.type === 'em'}<em>{@render inlines(one.of)}</em>{:else}<del>{@render inlines(one.of)}</del>{/if}{/each}
{/snippet}

{#snippet blocks(all: Block[])}
  {#each all as block, i (i)}
    {#if block.type === 'paragraph'}
      <p>{@render inlines(block.of)}</p>
    {:else if block.type === 'heading'}
      <!-- 画面の見出しの間に、深さの決まらない見出しを挟まない -->
      <p class={['heading', { large: block.depth <= 2 }]} role="heading" aria-level={block.depth + 2}>{@render inlines(block.of)}</p>
    {:else if block.type === 'code' && block.lang === 'mermaid' && diagram}
      {@render diagram(block.text)}
    {:else if block.type === 'code'}
      <div class="code">
        <div class="bar"><span>{block.lang}</span><CopyButton label={copy} onclick={() => onCopy(block.text)} /></div>
        <pre><code>{#if drawn}{@render drawn(block.lang, block.text)}{:else}{block.text}{/if}</code></pre>
      </div>
    {:else if block.type === 'quote'}
      <blockquote>{@render blocks(block.of)}</blockquote>
    {:else if block.type === 'list'}
      <svelte:element this={block.ordered ? 'ol' : 'ul'} start={block.ordered ? block.start : undefined}>
        {#each block.items as item, i (i)}
          <li class={{ task: item.checked !== null }}>
            {#if item.checked !== null}<span class={['box', { checked: item.checked }]} aria-hidden="true"></span>{/if}
            {@render blocks(item.of)}
          </li>
        {/each}
      </svelte:element>
    {:else if block.type === 'table'}
      <div class="table">
        <table>
          <thead>
            <tr>{#each block.head as cell, i (i)}<th style:text-align={block.align[i]}>{@render inlines(cell)}</th>{/each}</tr>
          </thead>
          <tbody>
            {#each block.rows as row, i (i)}
              <tr>{#each row as cell, i (i)}<td style:text-align={block.align[i]}>{@render inlines(cell)}</td>{/each}</tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else if block.type === 'math'}
      {#if math}{@render math(block.text, true)}{:else}<pre>{block.text}</pre>{/if}
    {:else if block.type === 'fold'}
      <details><summary>{@render inlines(block.title)}</summary>{@render blocks(block.of)}</details>
    {:else}
      <hr />
    {/if}
  {/each}
{/snippet}

<div class="markdown">
  {#if given}
    {#each given as { block, line }, i (i)}<div data-line={line}>{@render blocks([block])}</div>{/each}
  {:else}{@render blocks(parsed)}{/if}
</div>

<style>
  .markdown {
    overflow-wrap: anywhere;
    line-height: 1.7;
    user-select: text;
  }

  .markdown :global(> :first-child),
  blockquote > :global(:first-child),
  li > :global(p:first-of-type) {
    margin-block-start: 0;
  }

  .markdown :global(> :last-child),
  blockquote > :global(:last-child),
  li > :global(:last-child) {
    margin-block-end: 0;
  }

  p,
  ul,
  ol,
  blockquote,
  .code,
  .table {
    margin-block: var(--space-2);
  }

  .heading {
    margin-block: var(--space-4) var(--space-2);
    font-weight: 600;
  }

  .large {
    font-size: var(--text-xl);
  }

  ul,
  ol {
    padding-inline-start: var(--space-5);
  }

  li {
    margin-block: var(--space-1);
  }

  .task {
    position: relative;
    list-style: none;
  }

  .box {
    position: absolute;
    inset-block-start: 5px;
    inset-inline-start: -18px;
    box-sizing: border-box;
    width: 12px;
    height: 12px;
    border: 1px solid var(--muted);
    border-radius: var(--radius-s);
  }

  .checked {
    border-color: transparent;
    background: var(--done);
  }

  blockquote {
    margin-inline: 0;
    padding-inline-start: var(--space-3);
    border-inline-start: 2px solid var(--line);
    color: var(--muted);
  }

  a {
    color: var(--done);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .place {
    margin-inline-start: var(--space-1);
    color: var(--muted);
  }

  code {
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-m);
  }

  :not(pre) > code {
    padding: 1px var(--space-1);
    border-radius: var(--radius-s);
    background: var(--raised);
  }

  .code {
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-inline: var(--space-3) var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
    user-select: none;
  }

  pre {
    overflow-x: auto;
    margin: 0;
    padding: 0 var(--space-3) var(--space-2);
    line-height: 1.5;
    /* 折り返すと、字下げと桁の位置が分からなくなる */
    white-space: pre;
    overflow-wrap: normal;
  }

  .table {
    overflow-x: auto;
  }

  table {
    border-collapse: collapse;
  }

  th,
  td {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--line);
    text-align: start;
  }

  th {
    background: var(--raised);
    font-weight: 600;
  }

  summary {
    cursor: default;
  }

  hr {
    margin-block: var(--space-4);
    border: 0;
    border-block-start: 1px solid var(--line);
  }
</style>
