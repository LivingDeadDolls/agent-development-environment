<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte';
  import Button from './Button.svelte';

  /**
   * 「やめる」か「実行する」かを選ぶダイアログ。置くと開き、閉じると onClose が呼ばれる。
   * run は実行する中身で、失敗したら画面に出す文を返す（ダイアログは開いたまま）。成功したら閉じる。
   * 見せるだけなら submit と run を渡さない。
   */
  interface Props {
    title: string;
    /** 実行するボタンとやめるボタンの文字。working は、実行している間の、実行するボタンの文字 */
    submit?: string;
    working?: string;
    cancel: string;
    /** 元に戻せない操作の確認。Enter で誤って実行しないように、最初のフォーカスは「やめる」に置かれる */
    danger?: boolean;
    /** まだ実行できない（入力が足りないなど） */
    disabled?: boolean;
    run?: () => Promise<string | null>;
    /** 実行するものが 2 つあるとき、もう 1 つの、いちばん押してほしいもの。submit の左に出す */
    first?: { label: string; run: () => Promise<string | null> };
    /** もう 1 つの選び方（保存せずに閉じるなど）。押すと、run と同じように動く */
    other?: { label: string; run: () => Promise<string | null> };
    /** 実行中に「やめる」を押したときに、途中で止める。止まったら run は null を返す。渡さなければ、実行中は押せない */
    stop?: () => void;
    /** 閉じた後に呼ばれる。フォーカスが元の所に戻った後なので、次の画面へ移すならここで行う */
    onClose: () => void;
    /** 実行中、依頼済みの条件を変えられないように、欄に busy を渡せる */
    children: Snippet<[busy: boolean]>;
  }
  let { title, submit, working, cancel, danger = false, disabled = false, run, first, other, stop, onClose, children }: Props = $props();
  const id = $props.id();

  let dialog: HTMLDialogElement;
  let form: HTMLFormElement;
  let error = $state<string | null>(null);
  let busy = $state(false);

  onMount(() => {
    dialog.showModal();
    // 名前を変えるときは、そのまま打てば置き換わるように
    dialog.querySelector('input')?.select();
  });

  /** 失敗して押すものが入れ替わったときに、ダブルクリックの 2 回目で、別のものを押させない */
  const once = (event: MouseEvent) => event.detail > 1 && event.preventDefault();

  function onsubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!disabled) void start(run);
  }

  async function start(run?: () => Promise<string | null>) {
    if (busy || !run) return;
    busy = true;
    // やり直している間に、前の失敗が残っていると、もう失敗したように見える
    error = null;
    // 押せなくしたボタンからは、キーボードが外れる
    const at = document.activeElement as HTMLElement | null;
    try {
      error = await run();
    } finally {
      // 投げられても、閉じられるように
      busy = false;
    }
    if (error === null) return dialog.close();
    await tick();
    // 待つ間に入力欄へ移っていたら、そのまま打てるように
    if (dialog.querySelector(':focus')) return;
    // 元に戻せないものは、続けて Enter を押しても実行しないように、「やめる」に戻す
    (danger ? dialog.querySelector<HTMLElement>('form > div:last-child button') : at)?.focus();
  }
</script>

<!--
  外側（背景）を押しても閉じる。キーボードでは Escape で閉じる。実行中は閉じない（取り消せていないのに、取り消したように見える）。
  中の一覧（MenuList）を開いているときは、その一覧だけが閉じる。
  click で見ると、入力欄の文字を選ぶドラッグを外で離したときも閉じてしまう。
  mousedown を止めるのは、閉じて元の所に戻ったキーボードが、続きの mousedown で外れるため
-->
<!-- cancel で止めると、2 回目の Escape では届かずに閉じる -->
<svelte:window
  onkeydowncapture={(event) => {
    // 改行を打てる欄からも、キーで送れるように
    if (event.key === 'Enter' && event.metaKey && dialog.contains(document.activeElement)) return form.requestSubmit();
    if (!busy || event.key !== 'Escape') return;
    event.preventDefault();
    stop?.();
  }}
/>
<dialog
  bind:this={dialog}
  class={{ danger }}
  onclose={onClose}
  onmousedown={(event) => {
    // 外を押して閉じたときは、戻ったフォーカスを奪わない。開いたまま（候補を出していた）なら、欄から外す
    if (event.target === dialog && (busy || !dialog.open)) event.preventDefault();
  }}
  onpointerdown={(event) => event.target === dialog && !busy && !dialog.querySelector(':popover-open') && dialog.close()}
  aria-labelledby={id}
>
  <!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
  <form bind:this={form} {onsubmit}>
    <h2 {id}>{title}</h2>
    {@render children(busy)}
    {#if error}<p role="alert">{error}</p>{/if}
    <div>
      {#if other}<span><Button label={other.label} disabled={busy} onclick={() => void start(other.run)} /></span>{/if}
      <Button label={cancel} autofocus={danger} disabled={busy && !stop} onclick={() => (busy ? stop?.() : dialog.close())} />
      {#if first}<Button label={first.label} primary disabled={disabled || busy} onclick={(event) => event.detail < 2 && void start(first.run)} />{/if}
      {#if submit}<Button label={busy ? (working ?? submit) : submit} type="submit" primary={!danger} {danger} autofocus={!!other} {busy} {disabled} onclick={once} />{/if}
    </div>
  </form>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: min(620px, 94vw);
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-xl);
    background: var(--panel);
    box-shadow: var(--shadow-dialog);
    color: var(--fg);
  }

  .danger {
    width: min(460px, 92vw);
  }

  dialog::backdrop {
    background: var(--scrim);
    backdrop-filter: blur(4px);
  }

  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-5);
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    /* 空白の無い長い名前（URL など） */
    overflow-wrap: anywhere;
    font-size: var(--text-xl);
    font-weight: 600;
  }

  p {
    color: var(--err);
    font-size: var(--text-m);
    user-select: text;
  }

  div {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
  }

  /* ほかの選び方は、離して左に置く */
  span {
    margin-inline-end: auto;
  }
</style>
