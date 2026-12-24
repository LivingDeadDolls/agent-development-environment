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

  /** キーボードが、ページの中にある。document.activeElement は、ページからページへ移ると、前のページのままになる */
  let inside = false;
  $effect(() => {
    if (!frame) inside = false;
    // もう中にあるなら奪わない（入力欄を押して選んだとき、その欄から外れてしまう）
    if (!frame || !focused || inside) return;
    // 本体から見て、もうこのページにあることになっていると、focus() は何もしない
    frame.blur();
    frame.focus();
  });

  /** ページの中で起きたこと（apps/desktop/src/in-page.js が知らせる）を、ここで起きたのと同じに扱う。 */
  function onmessage({ source, data }: MessageEvent) {
    if (!frame || source !== frame.contentWindow) return;
    if (typeof data?.composing === 'boolean') frame.dispatchEvent(new CompositionEvent(data.composing ? 'compositionstart' : 'compositionend', { bubbles: true }));
    if (typeof data?.focus !== 'boolean') return;
    inside = data.focus;
    if (!inside) return;
    // 開いているメニューは、本体の中を押したときにしか閉じない
    for (const menu of document.querySelectorAll<HTMLElement>('[popover="auto"]:popover-open')) menu.hidePopover();
    // このペインを使い始めた（PaneView）
    frame.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    // ほかのアプリから戻ってきた（App の読み直し）
    dispatchEvent(new FocusEvent('focus'));
  }
</script>

<svelte:window {onmessage} />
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
