<script lang="ts" generics="P extends string">
  import { onMount, type Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';
  import type { IconName } from './icons.ts';

  /** 左に分類、右に選んだ分類の中身を出す、大きなダイアログ。置くと開き、閉じると onClose が呼ばれる。 */
  interface Props {
    title: string;
    /** 分類の列の、読み上げの名前 */
    label: string;
    close: string;
    /** group は、並べる見出し。続く分類が同じ見出しなら、まとめて 1 つ出す */
    pages: { id: P; label: string; icon: IconName; group: string }[];
    page: P;
    onClose: () => void;
    /** 右上の、閉じるボタンの左に置くもの */
    tools?: Snippet;
    /** 分類の上に置く検索欄 */
    search?: Snippet;
    /** 分類の代わりに並べる、見つかったもの（ボタン） */
    results?: Snippet;
    children: Snippet;
  }
  let { title, label, close, pages, page = $bindable(), onClose, tools, search, results, children }: Props = $props();
  const id = $props.id();
  let dialog: HTMLDialogElement;
  let nav: HTMLElement;
  let scroll: HTMLElement;
  // 分類（と、その並び）が変わったら、先頭から見せる
  $effect(() => {
    void [page, pages];
    scroll.scrollTop = 0;
  });
  /** 閉じる前に、打ちかけの欄を保存させる。開く前にキーボードの行き先が無かったときは、閉じるだけでは change が出ない */
  const leave = () => (document.activeElement as HTMLElement | null)?.blur();
  function shut() {
    leave();
    dialog.close();
  }

  /** 検索欄に移る。打ってあれば、打ち直せるように全部を選ぶ */
  export function focusSearch() {
    const input = nav.querySelector('input');
    input?.focus();
    input?.select();
  }
  /** ↑↓ で、検索欄と、並んでいるものの間を移る */
  function step(event: KeyboardEvent) {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!by || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    const stops = [...nav.querySelectorAll<HTMLElement>('input, button')];
    stops[stops.indexOf(document.activeElement as HTMLElement) + by]?.focus();
  }

  /** 項目（data-item が names のどれか。先のものを優先する）を見える所まで送り、少しの間だけ色を付け、中の部品に移る。後から読まれるものは、出るまで少し待つ。 */
  export async function reveal(names: string[]) {
    for (let i = 0; i < 60; i++) {
      await new Promise(requestAnimationFrame);
      if (!dialog?.open || !scroll) return;
      const all = [...scroll.querySelectorAll<HTMLElement>('[data-item]')];
      const item = names.map((name) => all.find((one) => one.dataset.item === name)).find(Boolean);
      if (!item) continue;
      item.scrollIntoView({ block: 'center' });
      item.animate({ background: ['var(--match)', 'var(--match)'] }, 1500);
      item.querySelector<HTMLElement>('button, input')?.focus({ preventScroll: true });
      return;
    }
  }

  let opened = 0;
  onMount(() => {
    dialog.showModal();
    opened = performance.now();
    // 最初の分類に、キーボードの枠が付いて見えないように
    dialog.focus();
  });
</script>

<!-- 外側（背景）を押しても閉じる。click で見ると、入力欄の文字を選ぶドラッグを外で離したときも閉じてしまう。
     開くボタンのダブルクリックの 2 回目と、開いている一覧を閉じるだけの押し下げでは、閉じない。
     mousedown を止めるのは、閉じて元の所に戻ったキーボードが、続きの mousedown で外れるため -->
<dialog
  bind:this={dialog}
  tabindex="-1"
  onclose={onClose}
  oncancel={leave}
  onmousedown={(event) => event.target === dialog && event.preventDefault()}
  onpointerdown={(event) => event.target === dialog && performance.now() - opened > 250 && !dialog.querySelector(':popover-open') && shut()}
  aria-labelledby={id}
>
  <div class="frame">
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <nav class="steady" bind:this={nav} aria-label={label} onkeydown={step}>
      <h2 {id}>{title}</h2>
      {#if search}<div class="search">{@render search()}</div>{/if}
      {#if results}
        {@render results()}
      {:else}
        {#each pages as one, i (one.id)}
          {#if one.group !== pages[i - 1]?.group}<h3 class="group">{one.group}</h3>{/if}
          <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
          <button type="button" tabindex="0" aria-current={one.id === page ? 'page' : undefined} onclick={() => (page = one.id)}><Icon name={one.icon} size={15} />{one.label}</button>
        {/each}
      {/if}
    </nav>
    <div class="page">
      <header>
        {@render tools?.()}
        <IconButton icon="close" size={16} label={close} onclick={shut} />
      </header>
      <div class="scroll steady" bind:this={scroll}>
        <div class="content">
          <h3>{pages.find((one) => one.id === page)?.label}</h3>
          {@render children()}
        </div>
      </div>
    </div>
  </div>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    overflow: hidden;
    width: min(880px, 94vw);
    height: min(640px, 90vh);
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-xl);
    outline: none;
    background: var(--panel);
    box-shadow: var(--shadow-dialog);
    color: var(--fg);
  }

  dialog::backdrop {
    background: var(--scrim);
    backdrop-filter: blur(4px);
  }

  .frame {
    display: grid;
    grid-template-columns: min(200px, 35%) minmax(0, 1fr);
    height: 100%;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--space-2) 0 var(--space-2) var(--space-2);
    border-inline-end: 1px solid var(--line);
    background: var(--bg);
  }

  h2,
  h3 {
    margin: 0;
    font-weight: 600;
  }

  h2 {
    padding: var(--space-2) var(--space-2) var(--space-3);
    font-size: var(--text-xl);
  }

  .search {
    display: flex;
    flex: none;
    padding-block-end: var(--space-2);
  }

  .group {
    margin: 0;
    padding: var(--space-3) var(--space-2) var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: normal;
  }

  h2 + .group {
    padding-block-start: 0;
  }

  nav :global(button) {
    flex: none;
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: 6px var(--space-2);
    border-radius: var(--radius-m);
    color: var(--muted);
    text-align: start;
  }

  nav :global(button:hover) {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
    color: var(--fg);
  }

  nav :global(button[aria-current]),
  nav :global(button[aria-current]:hover) {
    background: var(--raised);
    color: var(--fg);
  }

  nav :global(button:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .page {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  header {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    justify-content: flex-end;
    padding: var(--space-2);
  }

  .scroll {
    flex: 1;
    min-height: 0;
  }

  .content {
    max-width: 600px;
    margin-inline: auto;
    padding: 0 var(--space-5) var(--space-5);
  }

  .content > h3 {
    margin-block-end: var(--space-5);
    font-size: var(--text-2xl);
  }
</style>
