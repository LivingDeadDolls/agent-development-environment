<script lang="ts">
  /**
   * 乗せたときの説明。App に 1 つだけ置き、出したい要素には `data-tooltip="文"` を付ける。文は、何行でもよい。
   * 1 つずつの要素で受けないのは、WebKit が押せないボタンにマウスの動きを知らせないため。
   */
  const DELAY = 400;
  /** 下に出すのに要る高さ（px）と、2 行目からの 1 行ずつ */
  const ROOM = 40;
  const LINE = 20;
  let tip: HTMLDivElement;
  let shown = $state.raw({ text: '', x: 0, y: 0, above: false });
  let over: HTMLElement | null = null;
  let timer = 0;
  /** 最後にマウスが動いた場所 */
  let spot = '';
  /** マウスが止まったまま、中身のほうが動いて来た。次に動かすまで出さない */
  let still = false;

  function onpointerover(event: PointerEvent) {
    const next = (event.target as Element).closest<HTMLElement>('[data-tooltip]');
    if (next === over) return;
    hide();
    over = next;
    // 中身が替わると、WebKit は、止まっているマウスの下に来たものも知らせる
    still = spot === `${event.clientX},${event.clientY}`;
    if (next && !still) timer = window.setTimeout(show, DELAY);
  }

  function onpointermove({ clientX, clientY }: PointerEvent) {
    spot = `${clientX},${clientY}`;
    if (still && over) timer = window.setTimeout(show, DELAY);
    still = false;
  }

  function show() {
    const text = over?.dataset.tooltip;
    if (!over?.isConnected || !text) return;
    // 名前などの文字そのものは、途中で切れているときだけ出す
    const written = [...over.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim() === text);
    if (written && over.scrollWidth <= over.clientWidth) return;
    // メニューや一覧を開いている間は出さない（開いたものに重なる）
    if (document.querySelector('[popover="auto"]:popover-open')) return;
    const { left, width, top, bottom } = over.getBoundingClientRect();
    const above = bottom + ROOM + LINE * (text.split('\n').length - 1) > innerHeight;
    shown = { text, x: left + width / 2, y: above ? top : bottom, above };
    tip.showPopover();
  }

  /** 押した後などは、一度離れるまで出さない */
  function hide() {
    clearTimeout(timer);
    still = false;
    tip.hidePopover();
  }

  /** 窓の外へ出たとき（次に乗る要素が無い）。document の pointerleave では受けない: WebKit は要素にしか知らせない */
  function onpointerout(event: PointerEvent) {
    if (event.relatedTarget) return;
    hide();
    over = null;
  }
</script>

<!-- 押したこと・打ったことは capture で受ける。途中の要素が伝わりを止めても（タブの閉じるボタン、xterm.js）、説明を消す -->
<svelte:window {onpointermove} {onpointerover} {onpointerout} onpointerdowncapture={hide} onkeydowncapture={hide} onblur={hide} onscrollcapture={hide} />

<div bind:this={tip} popover="manual" role="tooltip" class={{ above: shown.above }} style:--x="{shown.x}px" style:--y="{shown.y}px">{shown.text}</div>

<style>
  div {
    --gap: var(--space-1);
    top: calc(var(--y) + var(--gap));
    left: var(--x);
    box-sizing: border-box;
    max-width: calc(100vw - 2 * var(--gap));
    margin: 0;
    padding: var(--space-1) var(--space-2);
    overflow: hidden;
    border: 1px solid var(--tip-line);
    border-radius: var(--radius-m);
    background: var(--tip);
    box-shadow: var(--shadow-float);
    color: var(--on-tip);
    font-size: var(--text-s);
    text-overflow: ellipsis;
    line-height: 1.5;
    white-space: pre;
    pointer-events: none;
    /* 真ん中にそろえ、窓の左右にはみ出す分だけ内側にずらす（100% は自分の幅） */
    translate: clamp(var(--gap) - var(--x), -50%, 100vw - 100% - var(--gap) - var(--x)) 0;
  }

  .above {
    top: auto;
    bottom: calc(100vh - var(--y) + var(--gap));
  }
</style>
