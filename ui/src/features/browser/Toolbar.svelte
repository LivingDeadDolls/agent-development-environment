<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getPages, getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import { shownAddress, type Page } from '../../domain/page.ts';
  import type { PageAct } from '../../ports/pages.ts';
  import Suggest from './Suggest.svelte';

  /** ページの上の行。戻る・進む・読み直しと、アドレスの欄。 */
  interface Props {
    page: Page;
    onGo: (typed: string) => void;
    onAct: (act: PageAct) => void;
    /** 欄を離れた。キーボードを、ページに戻す */
    onLeave: () => void;
    /** 要素を選んでいる途中か。null なら、選べるページが出ていない */
    picking: boolean | null;
    onPick: () => void;
    onShoot: () => void;
    /** 欄の後ろに置くもの。初めに、変えてある見え方の札、最後に「⋯」 */
    chips: Snippet;
    more: Snippet;
  }
  let { page, onGo, onAct, onLeave, picking, onPick, onShoot, chips, more }: Props = $props();
  const t = getTranslate();
  const pages = getPages();

  let bar: HTMLDivElement;
  /** 打っている途中のもの。null なら、今のページの URL を見せる */
  let typed = $state<string | null>(null);
  /** 欄に入ったばかり */
  let entered = false;
  let suggest = $state<Suggest>();
  const input = () => bar.querySelector('input')!;

  /** 欄に入り、すぐ打ち替えられるように、全部を選ぶ。 */
  export function edit() {
    // ページを使っていたなら、画面に戻さないと、打ったものがページに入り続ける
    pages.port.focus(null);
    input().focus();
    input().select();
  }

  // 打っている間に、ページが URL を変えても、打ったものは消さない
  $effect(() => {
    void page.url;
    if (document.activeElement !== input()) typed = null;
  });

  function leave() {
    typed = null;
    input().blur();
    onLeave();
  }

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape（FindBar と同じ）
    if (event.isComposing || event.keyCode === 229 || event.metaKey) return;
    if (suggest?.key(event)) return event.preventDefault();
    if (event.key === 'Escape') leave();
    else if (event.key === 'Enter' && input().value.trim()) {
      const { value } = input();
      typed = null;
      input().blur();
      onGo(value);
    } else return;
    event.preventDefault();
  }

  function pick(url: string) {
    typed = null;
    input().blur();
    onGo(url);
  }

  /** 押して入ったら、全部を選ぶ。文字の間を押し直したときと、ドラッグで選んだときは、そのままにする */
  function onmouseup() {
    const { selectionStart, selectionEnd } = input();
    if (entered && selectionStart === selectionEnd) input().select();
    entered = false;
  }
</script>

<div class="bar painted" bind:this={bar}>
  <IconButton icon="arrow-left" label={t('browser-back')} disabled={!page.back} onclick={() => onAct('back')} />
  <IconButton icon="arrow-right" label={t('browser-forward')} disabled={!page.forward} onclick={() => onAct('forward')} />
  {#if page.loading}
    <IconButton icon="close" label={t('browser-stop')} onclick={() => onAct('stop')} />
  {:else}
    <IconButton icon="reload" label={t('browser-reload')} disabled={!page.url} onclick={() => onAct('reload')} />
  {/if}
  <!-- type: 検索欄の「×」を出さない -->
  <SearchField type="text" label={t('browser-address-example')} aria-label={t('browser-address')} bind:value={() => typed ?? shownAddress(page.url), (value) => (typed = value)} {onkeydown} {onmouseup} onfocus={() => (entered = true)} onblur={() => (typed = null)} />
  {@render chips()}
  <IconButton icon="pick" label={t('page-pick')} disabled={picking === null} aria-pressed={!!picking} onclick={onPick} />
  <IconButton icon="camera" label={t('page-shot')} disabled={picking === null} onclick={onShoot} />
  {@render more()}
  {#if typed?.trim()}<Suggest bind:this={suggest} tab={page.tab} {typed} onGo={pick} />{/if}
  {#if page.loading}<div class="progress" style:width="{page.progress}%"></div>{/if}
</div>

<style>
  .bar {
    position: relative;
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1) var(--space-2);
    border-block-end: 1px solid var(--line);
    background: var(--panel-veil);
  }

  .bar :global([aria-pressed='true']) {
    background: var(--raised);
    color: var(--accent);
  }

  /* 読み込みの進み。下の線に重ねる */
  .progress {
    position: absolute;
    bottom: -1px;
    left: 0;
    height: 2px;
    background: var(--focus);
    transition: width 200ms;
  }
</style>
