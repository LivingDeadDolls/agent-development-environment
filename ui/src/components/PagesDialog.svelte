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
    /** group は、並べる見出し。続く分類が同じ見出しなら、まとめて 1 つ出す。mark は、名前の右の小さな印 */
    pages: { id: P; label: string; icon: IconName; group: string; mark?: string }[];
    page: P;
    onClose: () => void;
    /** 右上の、閉じるボタンの左に置くもの */
    tools?: Snippet;
    children: Snippet;
  }
  let { title, label, close, pages, page = $bindable(), onClose, tools, children }: Props = $props();
  const id = $props.id();
  let dialog: HTMLDialogElement;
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
    <nav aria-label={label}>
      <h2 {id}>{title}</h2>
      {#each pages as one, i (one.id)}
        {#if one.group !== pages[i - 1]?.group}<h3 class="group">{one.group}</h3>{/if}
        <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
        <button type="button" tabindex="0" aria-current={one.id === page ? 'page' : undefined} onclick={() => (page = one.id)}><Icon name={one.icon} size={15} />{one.label}{#if one.mark}<small>{one.mark}</small>{/if}</button>
      {/each}
    </nav>
    <div class="page">
      <header>
        {@render tools?.()}
        <IconButton icon="close" size={16} label={close} onclick={shut} />
      </header>
      <div class="scroll" bind:this={scroll}>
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
    overflow-y: auto;
    padding: var(--space-2);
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

  small {
    margin-inline-start: auto;
    font-size: var(--text-xs);
    opacity: 0.7;
  }

  nav button {
    flex: none;
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: 6px var(--space-2);
    border-radius: var(--radius-m);
    color: var(--muted);
    text-align: start;
  }

  nav button:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
    color: var(--fg);
  }

  nav button[aria-current],
  nav button[aria-current]:hover {
    background: var(--raised);
    color: var(--fg);
  }

  nav button:focus-visible {
    outline: 2px solid var(--accent);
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
    overflow-y: auto;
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
