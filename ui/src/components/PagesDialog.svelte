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
    pages: { id: P; label: string; icon: IconName }[];
    page: P;
    onClose: () => void;
    children: Snippet;
  }
  let { title, label, close, pages, page = $bindable(), onClose, children }: Props = $props();
  const id = $props.id();
  let dialog: HTMLDialogElement;
  onMount(() => {
    dialog.showModal();
    // 最初の分類に、キーボードの枠が付いて見えないように
    dialog.focus();
  });
</script>

<!-- 外側（背景）を押しても閉じる。click で見ると、入力欄の文字を選ぶドラッグを外で離したときも閉じてしまう -->
<dialog bind:this={dialog} tabindex="-1" onclose={onClose} onpointerdown={(event) => event.target === dialog && dialog.close()} aria-labelledby={id}>
  <div class="frame">
    <nav aria-label={label}>
      <h2 {id}>{title}</h2>
      {#each pages as one (one.id)}
        <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
        <button type="button" tabindex="0" aria-current={one.id === page ? 'page' : undefined} onclick={() => (page = one.id)}><Icon name={one.icon} size={15} />{one.label}</button>
      {/each}
    </nav>
    <div class="page">
      <header><IconButton icon="close" size={16} label={close} onclick={() => dialog.close()} /></header>
      <div class="scroll">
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
    grid-template-columns: 200px minmax(0, 1fr);
    height: 100%;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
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

  nav button {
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

  h3 {
    margin-block-end: var(--space-5);
    font-size: var(--text-2xl);
  }
</style>
