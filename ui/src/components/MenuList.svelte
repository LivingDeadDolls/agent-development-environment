<script lang="ts" module>
  import type { IconName } from './icons.ts';

  export interface MenuItem {
    label: string;
    icon?: IconName;
    onclick?: () => void;
    /** 横に開く一覧 */
    submenu?: MenuItem[];
    /** 選ぶ欄で、今選んでいるもの */
    selected?: boolean;
  }
</script>

<script lang="ts">
  import { findTyped } from '../domain/find-typed.ts';
  import Icon from './Icon.svelte';
  import MenuList from './MenuList.svelte';

  /**
   * 押すと開く一覧。開くボタン（popovertarget に id を渡す）のすぐ次に置くか、openAt で開く。外を押すか Escape で閉じる。
   * choice は、1 つを選ぶ欄の一覧。ボタンの真下に同じ幅で開き、打った文字で始まる行へ移れる。
   * beside は、行の横に開く一覧（submenu）。選んだら、done で親ごと閉じる。
   */
  interface Props {
    id: string;
    label: string;
    items: MenuItem[];
    choice?: boolean;
    beside?: boolean;
    done?: () => void;
  }
  let { id, label, items, choice = false, beside = false, done = () => list.hidePopover() }: Props = $props();

  let list: HTMLDivElement;
  let at = $state({ x: 0, y: 0, width: 0, height: 0 });
  /** 続けて打った文字。間が空いたら、打ち直しとみなす */
  let typed = '';
  let timer = 0;
  let hover = 0;
  /** 最後にマウスが動いた場所。窓全体で覚える（一覧をキーで開いたとき、止まっているマウスの下に行が現れる） */
  let spot = '';
  /** 開く前にフォーカスのあった所 */
  let before: Element | null = null;

  /** openAt で開いた場所。無ければ、ボタンの下に出す */
  let point: DOMRect | null = null;

  export function openAt(x: number, y: number) {
    point = new DOMRect(x, y);
    list.showPopover();
  }

  const first = (of: Element) => of.querySelector<HTMLElement>(':scope > button');

  function place() {
    const from = point ?? list.previousElementSibling?.getBoundingClientRect();
    if (!from) return;
    const parent = beside && list.parentElement?.getBoundingClientRect();
    at = parent ? { x: parent.right, y: from.top, width: parent.width, height: 0 } : { x: from.left, y: from.bottom, width: from.width, height: from.height };
  }

  /** 乗せた行だけを明るくし（フォーカスも移す）、その横の一覧を開き、ほかの行のものは閉じる。少し待つのは、開いた一覧へ斜めに動かす間に、通った行のものに変わらないように */
  function onpointerover({ target, clientX, clientY }: PointerEvent) {
    // キーで一覧が送られたときも、WebKit は止まっているマウスの下に来た行を知らせる。動いていなければ、キーで選んだ行を奪わない
    if (spot === `${clientX},${clientY}`) return;
    clearTimeout(hover);
    const row = (target as Element).closest('button');
    if (!row || row.parentElement !== list) return;
    row.focus();
    hover = window.setTimeout(() => (row.popoverTargetElement ? row.click() : list.querySelector<HTMLElement>(':scope > :popover-open')?.hidePopover()), 200);
  }

  function ontoggle({ newState }: ToggleEvent) {
    // マウスで開いた横の一覧は、まだどの行も選んでいない
    if (newState !== 'open' || (beside && list.previousElementSibling?.matches(':hover'))) return;
    (list.querySelector<HTMLElement>('[aria-selected="true"]') ?? first(list))?.focus();
  }

  function onbeforetoggle({ newState }: ToggleEvent) {
    if (newState === 'open') {
      before = document.activeElement;
      return place();
    }
    clearTimeout(hover);
    // 外を押して閉じたときと、横の一覧だけを閉じるときは、ブラウザがフォーカスを戻さない。開く前の所（横の一覧は、親の行）に戻す
    if (list.contains(document.activeElement)) ((beside ? list.previousElementSibling : before) as HTMLElement | null)?.focus();
  }

  function onkeydown(event: KeyboardEvent) {
    // Tab は、閉じてから次へ進む（フォーカスは開く前にあった所に戻り、そこから移る）。開いたままだと、下の欄に重なる。
    // 選ぶ欄でないメニューは、閉じるだけ（進むと、戻った先のターミナルからも外れる）
    if (event.key === 'Tab') {
      if (!choice) event.preventDefault();
      return list.hidePopover();
    }
    // 横に開いた一覧が受け取ったもの
    if (event.defaultPrevented) return;
    const buttons = [...list.querySelectorAll<HTMLButtonElement>(':scope > button')];
    const now = buttons.findIndex((b) => b === document.activeElement);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    let next = -1;
    if (step) next = (now + step + buttons.length) % buttons.length;
    else if (event.key === 'Escape' || (beside && event.key === 'ArrowLeft')) list.hidePopover();
    else if (event.key === 'ArrowRight' && buttons[now]?.popoverTargetElement) {
      buttons[now].click();
      first(buttons[now].popoverTargetElement)?.focus();
    }
    // 空白は、名前の途中で打ったときだけ文字とみなす（最初なら、その行を選ぶ）
    else if (choice && event.key.length === 1 && !event.metaKey && !event.ctrlKey && (event.key !== ' ' || typed)) {
      typed += event.key;
      clearTimeout(timer);
      timer = window.setTimeout(() => (typed = ''), 700);
      next = findTyped(
        items.map((item) => item.label),
        typed,
        now,
      );
    } else return;
    // Escape で、下にあるダイアログまで閉じないように
    event.preventDefault();
    buttons[next]?.focus();
  }
</script>

<!-- 位置は開いたときに決めるので、スクロールでボタンが動いたら閉じる -->
<svelte:window onpointermove={({ clientX, clientY }) => (spot = `${clientX},${clientY}`)} onresize={place} onscrollcapture={({ target }) => target !== list && (target as Node).contains(list) && list.hidePopover()} />

<div
  bind:this={list}
  {id}
  class={{ choice, beside }}
  popover="auto"
  role={choice ? 'listbox' : 'menu'}
  tabindex="-1"
  aria-label={label}
  style:--x="{at.x}px"
  style:--y="{at.y}px"
  style:--width="{at.width}px"
  style:--height="{at.height}px"
  {onbeforetoggle}
  {ontoggle}
  {onkeydown}
  {onpointerover}
>
  {#each items as { label, icon, onclick, selected, submenu }, i}
    <button
      type="button"
      popovertarget={submenu && `${id}-${i}`}
      popovertargetaction="show"
      aria-haspopup={submenu && 'menu'}
      role={choice ? 'option' : 'menuitem'}
      aria-selected={choice ? !!selected : undefined}
      onclick={() => {
        if (submenu) return;
        done();
        onclick?.();
      }}
    >
      {#if icon}<Icon name={icon} size={14} />{/if}
      <span>{label}</span>
      {#if selected}<Icon name="check" size={12} />{/if}
      {#if submenu}<Icon name="chevron-right" size={12} />{/if}
    </button>
    {#if submenu}<MenuList id={`${id}-${i}`} {label} items={submenu} beside {done} />{/if}
  {/each}
</div>

<style>
  div {
    --gap: var(--space-1);
    top: calc(var(--y) + var(--gap));
    left: var(--x);
    box-sizing: border-box;
    min-width: 224px;
    margin: 0;
    padding: var(--space-1) 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--fg);
    /* 窓の右と下にはみ出す分だけ、内側にずらす（100% は自分の大きさ） */
    translate: min(0px, 100vw - 100% - var(--x) - var(--gap)) min(0px, 100vh - 100% - var(--y) - 2 * var(--gap));
  }

  .choice {
    width: var(--width);
    min-width: 0;
    max-height: calc(max(100vh - var(--y), var(--y) - var(--height)) - 2 * var(--gap));
    overflow-y: auto;
    /* 下に収まらないときだけ、ボタンの上に出す（はみ出す量に大きな数を掛けて、0 か、上に出す量のどちらかにする） */
    translate: 0 max(-100% - var(--height) - 2 * var(--gap), min(0px, (100vh - 100% - var(--y) - 2 * var(--gap)) * 9999));
  }

  .beside {
    /* 1 つ目の行を、親の行とそろえる（余白と枠線の分だけ上へ） */
    top: calc(var(--y) - var(--space-1) - 1px);
    min-width: 128px;
    /* 右に収まらないときだけ、親の左に出す（.choice と同じ計算） */
    translate: max(-100% - var(--width), min(0px, (100vw - 100% - var(--x) - var(--gap)) * 9999)) min(0px, 100vh - 100% - var(--y) - var(--gap));
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    width: 100%;
    padding: 6px var(--space-3);
    outline: none;
    font-size: var(--text-m);
    text-align: start;
  }

  span {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 行の頭のアイコン */
  button > :global(svg:first-child) {
    color: var(--muted);
  }

  /* 横の一覧を開いている行 */
  button:has(+ :global(:popover-open)),
  button:hover,
  button:focus-visible {
    background: var(--raised);
  }
</style>
