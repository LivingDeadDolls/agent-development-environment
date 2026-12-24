<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getPlugins, getQuicks, getTranslate } from '../../app/context.ts';
  import { waysOf } from '../../app/quicks.svelte.ts';
  import Dialog from '../../components/Dialog.svelte';
  import type { Quick } from '../../domain/quick.ts';

  /** リポジトリに書いてあるコマンドを、初めて動かすときと、中身が変わったときに、見せて確かめる。 */
  let { quick }: { quick: Quick } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const plugins = getPlugins();
  const quicks = getQuicks();
  const way = $derived(waysOf(t, plugins, quick.to).find(({ value }) => value === quick.to)!.label);
  let text: HTMLPreElement;
  /** 最後まで見せた。入りきらない続きに気づかないまま、許可されないように */
  let seen = $state(false);
  const look = () => (seen ||= text.scrollTop + text.clientHeight >= text.scrollHeight - 1);
  onMount(look);
</script>

<Dialog title={t('quick-allow-title', { name: quick.name })} submit={t('quick-allow-submit')} cancel={t('dialog-cancel')} danger disabled={!seen} run={() => attempt(quicks.allow)} onClose={() => (quicks.asking = null)}>
  <p>{t('quick-allow-detail')}</p>
  <div>
    <span>{way}</span>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex: キーボードでも、下まで送れるように -->
    <pre bind:this={text} tabindex="0" onscroll={look}>{quick.run}</pre>
    {#if !seen}<span>{t('quick-allow-more')}</span>{/if}
  </div>
</Dialog>

<style>
  p {
    margin: 0;
    font-size: var(--text-m);
    line-height: 1.5;
  }

  div {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  span {
    color: var(--muted);
    font-size: var(--text-s);
  }

  pre {
    overflow: auto;
    max-height: 40vh;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-size: var(--text-m);
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  pre:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
</style>
