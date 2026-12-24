<script lang="ts">
  import { getPlugins, getTranslate } from '../../app/context.ts';

  /**
   * プラグインの HTML のページ。本体とは別のオリジンから配り（apps/desktop/src/pages.rs）、sandbox で囲む。
   * どちらかが欠けると、ページから本体の画面とアプリの操作に触れる（ARCHITECTURE.md §3）。
   */
  let { kind, focused }: { kind: string; focused: boolean } = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const page = $derived(plugins.pages.find((one) => one.kind === kind));
  let frame = $state<HTMLIFrameElement>();

  $effect(() => {
    if (focused) frame?.focus();
  });

  /** ページの中を押しても、ここには、窓からキーボードが外れたことしか届かない。ペインを使い始めたと分かるようにする */
  function onblur() {
    if (frame && document.activeElement === frame) frame.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
  }
</script>

<svelte:window {onblur} />
{#if page}
  <!-- svelte-ignore a11y_missing_attribute -->
  <iframe bind:this={frame} aria-label={page.title} src={page.url} sandbox="allow-scripts allow-same-origin"></iframe>
{:else if plugins.all.length}
  <p>{t('page-missing', { page: kind })}</p>
{/if}

<style>
  iframe {
    flex: 1;
    min-height: 0;
    border: 0;
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }
</style>
