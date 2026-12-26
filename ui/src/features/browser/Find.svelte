<script lang="ts">
  import { onMount } from 'svelte';
  import { getPages, getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
  import SearchField from '../../components/SearchField.svelte';

  /** ページの中を探す欄。上から下へ探していく。 */
  let { tab, onClose }: { tab: string; onClose: () => void } = $props();
  const t = getTranslate();
  const pages = getPages();
  let bar: HTMLDivElement;
  let text = $state('');
  /** 見つかった数と、今いる所（1 から） */
  let found = $state({ count: 0, index: 0 });

  const seek = (turn: number) => pages.port.tool<typeof found>(tab, 'seek', [text, turn]).then((now) => (found = now), () => (found = { count: 0, index: 0 }));

  /** 開いているときにもう一度 ⌘F を押したら、打ち直せるように全部を選ぶ */
  export function focus() {
    pages.port.focus(null);
    const input = bar.querySelector('input');
    input?.focus();
    input?.select();
  }
  onMount(() => {
    focus();
    // 付けた色を消す
    return () => void pages.port.tool(tab, 'seek', ['', 0]).catch(() => {});
  });

  /** ボタンで前後に移る。キーボードは欄に戻す（WebKit は、押したボタンにフォーカスを入れず、欄から外すだけ） */
  function step(turn: number) {
    void seek(turn);
    bar.querySelector('input')?.focus();
  }

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape（ターミナルの検索と同じ）
    if (event.isComposing || event.keyCode === 229 || event.metaKey) return;
    if (event.key === 'Escape') onClose();
    else if (event.key === 'Enter') void seek(event.shiftKey ? -1 : 1);
    else return;
    event.preventDefault();
  }
</script>

<div bind:this={bar} role="search" {@attach pages.over}>
  <SearchField label={t('page-find')} bind:value={text} oninput={() => void seek(0)} {onkeydown} />
  <span role="status">{#if text}{found.count ? t('find-count', found) : t('find-none')}{/if}</span>
  <IconButton icon="arrow-up" label={t('page-find-previous')} disabled={!found.count} onclick={() => step(-1)} />
  <IconButton icon="arrow-down" label={t('page-find-next')} disabled={!found.count} onclick={() => step(1)} />
  <IconButton icon="close" label={t('dialog-close')} onclick={onClose} />
</div>

<style>
  div {
    position: absolute;
    top: var(--space-1);
    right: var(--space-4);
    z-index: 1;
    display: flex;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    width: min(340px, calc(100% - 2 * var(--space-4)));
    padding: var(--space-1);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
  }

  span {
    flex: none;
    color: var(--muted);
    font-size: var(--text-s);
    white-space: nowrap;
  }
</style>
