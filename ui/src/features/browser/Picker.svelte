<script lang="ts">
  import { onMount } from 'svelte';
  import { getHost, getPages, getTranslate } from '../../app/context.ts';
  import type { Box, Note, NoteKind, Spot } from '../../domain/page.ts';
  import NoteCard from './NoteCard.svelte';

  /**
   * ページの要素を選ぶ板。ページの上に重ね、押したことは、ページに渡さない。押すとメモを書く札が出る。ドラッグで囲むと、そこを撮る。
   * scale は、ページの 1px が画面の何 px か。
   */
  interface Props {
    tab: string;
    notes: Note[];
    scale: number;
    /** 見えているか。隠れている間は、ページを動かさない */
    shown: boolean;
    /** メモの書きかけ */
    draft?: string;
    /** 付けられたら true */
    onAdd: (target: string, text: string, kind: NoteKind) => Promise<boolean>;
    /** 囲んだ所（ページの px） */
    onArea: (area: Box) => void;
    onClose: () => void;
  }
  let { tab, notes, scale, shown, draft = $bindable(''), onAdd, onArea, onClose }: Props = $props();
  const t = getTranslate();
  const pages = getPages();
  const host = getHost();

  /** これより動かしたら、押したのではなく、囲んだとみなす（px） */
  const DRAG = 6;
  let board: HTMLDivElement;
  /** 指している要素 */
  let spot = $state.raw<Spot | null>(null);
  /** 選んで、メモを書いている要素 */
  let chosen = $state.raw<Spot | null>(null);
  /** 囲んでいる所（画面の px） */
  let area = $state.raw<Box | null>(null);
  let start: { x: number; y: number } | null = null;
  /** メモの付いた要素の、今の場所 */
  let marks = $state.raw<(Box | null)[]>([]);

  const ask = <T,>(tool: string, ...args: unknown[]): Promise<T | null> => pages.port.tool<T | null>(tab, tool, args).catch(() => null);

  let wanted: [number, number] | null = null;
  let looking: Promise<void> | null = null;
  /** その場所の要素を聞く。動かしている間は、返事が来てから、今の場所だけを聞く */
  function look(x: number, y: number): Promise<void> {
    wanted = [x / scale, y / scale];
    return (looking ??= (async () => {
      while (wanted) {
        const at = wanted;
        wanted = null;
        spot = await ask<Spot>('at', ...at);
      }
      looking = null;
    })());
  }

  /** 押したまま、板の外へ出ることがある。見えていない所は撮らない */
  const place = ({ clientX, clientY }: PointerEvent | WheelEvent) => {
    const { left, top, width, height } = board.getBoundingClientRect();
    return { x: Math.min(Math.max(clientX - left, 0), width), y: Math.min(Math.max(clientY - top, 0), height) };
  };

  function onpointermove(event: PointerEvent) {
    // 離したことが、届かないことがある
    if (start && !event.buttons) return;
    const { x, y } = place(event);
    if (start && (area || Math.hypot(x - start.x, y - start.y) > DRAG)) {
      area = { x: Math.min(x, start.x), y: Math.min(y, start.y), width: Math.abs(x - start.x), height: Math.abs(y - start.y) };
      spot = null;
    } else if (!chosen) void look(x, y);
  }

  function onpointerdown(event: PointerEvent) {
    if (event.button !== 0 || event.target !== board) return;
    event.preventDefault();
    board.setPointerCapture(event.pointerId);
    chosen = null;
    start = place(event);
  }

  async function onpointerup(event: PointerEvent) {
    if (!start) return;
    start = null;
    if (area) {
      const { x, y, width, height } = area;
      area = null;
      return onArea({ x: x / scale, y: y / scale, width: width / scale, height: height / scale });
    }
    const { x, y } = place(event);
    await look(x, y);
    chosen = spot;
  }

  async function onwheel(event: WheelEvent) {
    if (chosen) return;
    const { x, y } = place(event);
    await ask('scroll', `${Math.round(x / scale)},${Math.round(y / scale)}`, event.deltaX / scale, event.deltaY / scale);
    void look(x, y);
  }

  async function onkeydown(event: KeyboardEvent) {
    // 札の中で打っているもの
    if (chosen || event.target !== board) return;
    const near = { ArrowUp: false, ArrowDown: true }[event.key];
    if (event.key === 'Escape') onClose();
    else if (event.key === 'Enter' && spot) chosen = spot;
    else if (near !== undefined && spot) spot = (await ask<Spot>('near', spot.ref, near)) ?? spot;
    else return;
    event.preventDefault();
  }

  /** 選んでいる要素のことを写す（⌘C） */
  async function oncopy(event: ClipboardEvent) {
    if (chosen || !spot) return;
    event.preventDefault();
    const text = await pages.port.inspect(tab, spot.ref).catch(() => null);
    if (text) host.copy(text);
  }

  function rest() {
    chosen = null;
    draft = '';
    board.focus();
  }

  onMount(() => {
    pages.port.focus(null);
    board.focus();
  });
  // メモの付いた要素に、番号の印を付ける。ページが動くので、出している間は聞き続ける
  $effect(() => {
    if (!shown) return;
    const selectors = notes.map(({ selector }) => selector);
    let timer = 0;
    let over = false;
    void (async () => {
      const refs = await Promise.all(selectors.map((selector) => ask<Spot>('again', selector)));
      const follow = async () => {
        const boxes = await ask<(Box | null)[]>('boxes', refs.map((found) => found?.ref ?? 'e0'));
        if (over) return;
        marks = boxes ?? [];
        timer = window.setTimeout(follow, 300);
      };
      if (refs.length && !over) await follow();
    })();
    return () => {
      over = true;
      clearTimeout(timer);
      marks = [];
    };
  });

  const framed = $derived(chosen ?? spot);
  const style = ({ x, y, width, height }: Box, by = scale) => `left:${x * by}px;top:${y * by}px;width:${width * by}px;height:${height * by}px`;
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="board" role="application" aria-label={t('page-pick')} tabindex="0" bind:this={board} {@attach pages.over} {onpointermove} {onpointerdown} {onpointerup} {onwheel} {onkeydown} {oncopy}>
  {#each marks as box, i (i)}
    {#if box}<span class="mark" style:left="{box.x * scale}px" style:top="{box.y * scale}px">{notes[i]?.id}</span>{/if}
  {/each}
  {#if framed}
    <div class="frame" style={style(framed.box)}></div>
    <span class="label" style:left="{Math.max(0, framed.box.x * scale)}px" style:top="{Math.max(0, framed.box.y * scale - 22)}px">{framed.label}</span>
  {/if}
  {#if area}<div class="frame area" style={style(area, 1)}></div>{/if}
  {#if chosen}
    {#key chosen}<NoteCard spot={chosen} {scale} bind:text={draft} onAdd={async (kind) => (await onAdd(chosen!.ref, draft, kind)) && rest()} onClose={rest} />{/key}
  {:else}
    <p class="hint">{t('page-pick-hint')}</p>
  {/if}
</div>

<style>
  .board {
    position: absolute;
    inset: 0;
    overflow: hidden;
    outline: none;
    cursor: crosshair;
  }

  .frame {
    position: absolute;
    box-sizing: border-box;
    border: 2px solid var(--focus);
    border-radius: var(--radius-s);
    background: color-mix(in srgb, var(--focus) 14%, transparent);
    pointer-events: none;
  }

  .area {
    border-style: dashed;
    background: none;
  }

  .label,
  .mark {
    position: absolute;
    max-width: 100%;
    overflow: hidden;
    padding: 2px 6px;
    border-radius: var(--radius-s);
    background: var(--focus);
    color: var(--on-accent);
    font-size: var(--text-s);
    line-height: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }

  .mark {
    transform: translate(-50%, -50%);
    border-radius: var(--radius-l);
    font-weight: 600;
  }

  .hint {
    position: absolute;
    inset-block-end: var(--space-3);
    inset-inline: 0;
    width: max-content;
    max-width: calc(100% - 2 * var(--space-4));
    margin: 0 auto;
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    font-size: var(--text-s);
    pointer-events: none;
  }
</style>
