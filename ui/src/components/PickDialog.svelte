<script lang="ts" generics="T">
  import { onMount, tick, type Snippet } from 'svelte';

  /** 打って絞り込み、1 つを選ぶ画面。上のほうに出す。置くと開き、選ぶか閉じると onClose が呼ばれる。 */
  interface Props {
    label: string;
    /** 欄が空のときに薄く出す文字 */
    hint: string;
    query: string;
    rows: T[];
    row: Snippet<[row: T]>;
    /** rows は、まだ前に打ったものの答え。この間の Enter は、答えが届いてから、一番上のものを選ぶ */
    stale: boolean;
    /** 行の上に出す文（見つからない、失敗した） */
    note: string | null;
    /** 閉じた後に呼ばれる */
    onPick: (row: T) => void;
    onClose: () => void;
  }
  let { label, hint, query = $bindable(), rows, stale, row, note, onPick, onClose }: Props = $props();
  const id = $props.id();
  let dialog: HTMLDialogElement;
  let list: HTMLDivElement;
  let at = $state(0);
  // 打つたびに、一番良いものから
  $effect(() => {
    void query;
    at = 0;
  });
  onMount(() => dialog.showModal());
  /** 答えを待って、選ぶ */
  let wanted = $state(false);
  $effect(() => {
    if (stale || !wanted) return;
    wanted = false;
    pick(rows[0]);
  });

  function pick(one: T | undefined) {
    if (one === undefined) return;
    dialog.close();
    onPick(one);
  }
  function onkeydown(event: KeyboardEvent) {
    const move = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 }[event.key] ?? (event.ctrlKey ? { n: 1, p: -1 }[event.key] : undefined);
    if (!move || event.isComposing || !rows.length) return;
    event.preventDefault();
    // 1 つずつなら、端から端へ回る
    at = Math.abs(move) === 1 ? (at + move + rows.length) % rows.length : Math.max(0, Math.min(rows.length - 1, at + move));
    void tick().then(() => list.children[at]?.scrollIntoView({ block: 'nearest' }));
  }
</script>

<!-- 外側（背景）を押しても閉じる。mousedown を止めるのは、閉じて元の所に戻ったキーボードが、続きの mousedown で外れるため -->
<dialog
  bind:this={dialog}
  aria-label={label}
  onclose={onClose}
  onmousedown={(event) => event.target === dialog && event.preventDefault()}
  onpointerdown={(event) => event.target === dialog && dialog.close()}
>
  <!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
  <form
    onsubmit={(event) => {
      event.preventDefault();
      if (stale) wanted = true;
      else pick(rows[at]);
    }}
  >
    <input
      type="text"
      bind:value={query}
      placeholder={hint}
      aria-label={label}
      role="combobox"
      aria-expanded="true"
      aria-controls="{id}-list"
      aria-activedescendant={rows[at] === undefined ? undefined : `${id}-${at}`}
      autocomplete="off"
      autocapitalize="off"
      autocorrect="off"
      spellcheck={false}
      {onkeydown}
    />
    {#if note}<p role="status">{note}</p>{/if}
    <div bind:this={list} id="{id}-list" class="list" role="listbox" aria-label={label}>
      {#each rows as one, i (i)}
        <button type="button" id="{id}-{i}" role="option" tabindex="-1" aria-selected={i === at} onpointermove={() => (at = i)} onclick={() => pick(one)}>{@render row(one)}</button>
      {/each}
    </div>
  </form>
</dialog>

<style>
  dialog {
    top: 12vh;
    box-sizing: border-box;
    width: min(640px, 94vw);
    margin-block: 0;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--panel);
    box-shadow: var(--shadow-dialog);
    color: var(--fg);
  }

  /* 下の画面を見ながら選べるように、暗くしない */
  dialog::backdrop {
    background: transparent;
  }

  form {
    display: flex;
    flex-direction: column;
    max-height: 60vh;
  }

  input {
    padding: var(--space-3) var(--space-4);
    border: 0;
    border-block-end: 1px solid var(--line);
    outline: none;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: var(--text-xl);
  }

  .list {
    overflow-y: auto;
  }

  .list:not(:empty) {
    padding-block: var(--space-1);
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    width: 100%;
    height: 28px;
    padding-inline: var(--space-4);
    font-size: var(--text-m);
    text-align: start;
  }

  [aria-selected='true'] {
    background: var(--raised);
  }

  p {
    margin: 0;
    padding: var(--space-3) var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }
</style>
