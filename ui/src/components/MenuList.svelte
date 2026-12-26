<script lang="ts" module>
  import { on } from 'svelte/events';
  import { createSubscriber } from 'svelte/reactivity';
  import type { Status } from '../domain/layout.ts';
  import type { IconName } from './icons.ts';

  // キーで開く前から、最後にマウスが動いた場所を覚える。窓で 1 回だけ受け取り、一覧がすべて消えたら外す。
  let spot = '';
  const trackPointer = createSubscriber(() => {
    spot = '';
    return on(window, 'pointermove', ({ clientX, clientY }) => (spot = `${clientX},${clientY}`));
  });

  export interface MenuItem {
    label: string;
    /** 名前の下に出す、短い説明 */
    detail?: string;
    /** 名前の後ろに出す、短い文字 */
    badge?: string | null;
    /** 名前の左に出す、割合の円。どれかにあれば、無い行も左を空けて、名前の頭をそろえる */
    meter?: { ratio: number; tone: 'warning' | 'error' | null; label: string } | null;
    /** 表のアイコンか、画像の URL か、プログラムの状態 */
    icon?: IconName | { image: string } | { status: Status; label: string };
    onclick?: () => void;
    /** 横に開く一覧 */
    submenu?: MenuItem[];
    /** 行の右端の「›」で、横に開く一覧。行そのものを押すと、onclick */
    more?: { label: string; items: MenuItem[] };
    /** 今選んでいるもの */
    selected?: boolean;
    /** 行の右端の「×」。押しても、一覧は開いたまま */
    close?: { label: string; onclick: (event: MouseEvent) => void };
    /** 上に区切りの線を引く */
    lined?: boolean;
  }
</script>

<script lang="ts">
  import { getAbortSignal } from 'svelte';
  import { findTyped } from '../domain/find-typed.ts';
  import Badge from './Badge.svelte';
  import Donut from './Donut.svelte';
  import Icon from './Icon.svelte';
  import MenuList from './MenuList.svelte';
  import StatusMark from './StatusMark.svelte';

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
    onopen?: () => void;
  }
  let { id, label, items, choice = false, beside = false, done = () => list.hidePopover(), onopen }: Props = $props();

  const metered = $derived(items.some(({ meter }) => meter));
  let list: HTMLDivElement;
  let at = $state({ x: 0, y: 0, width: 0, height: 0 });
  /** 親が左に開いている。その先も左に開く（右に折り返すと、元の一覧を覆う） */
  let back = $state(false);
  /** 続けて打った文字。間が空いたら、打ち直しとみなす */
  let typed = '';
  let timer = 0;
  let hover = 0;
  let opened = $state(false);
  /** 開く前にフォーカスのあった所。開いている間にそこが消えて（一覧からタブを閉じたとき）、ほかの所から戻って来たら、そこに替える */
  let before: Element | null = null;

  /** openAt で開いた場所。無ければ、ボタンの下に出す */
  let point: DOMRect | null = null;

  export function openAt(x: number, y: number) {
    point = new DOMRect(x, y);
    list.showPopover();
  }

  const rows = (of: Element) => [...of.querySelectorAll<HTMLButtonElement>(':scope > button:not(.close, .more)')];
  /** その行の横の一覧を開くボタン。行そのものか、右端の「›」 */
  const opener = (row: HTMLButtonElement) => (row.nextElementSibling?.matches('.more') ? (row.nextElementSibling as HTMLButtonElement) : row);
  /** この一覧を横に開いた、親の行 */
  const parentRow = () => list.parentElement && rows(list.parentElement).find((row) => opener(row).popoverTargetElement === list);

  function place() {
    const from = point ?? list.previousElementSibling?.getBoundingClientRect();
    if (!from) return;
    const parent = beside && list.parentElement?.getBoundingClientRect();
    back = !!parent && list.parentElement!.matches('.beside') && parent.left < list.parentElement!.parentElement!.getBoundingClientRect().left;
    at = parent ? { x: parent.right, y: from.top, width: parent.width, height: 0 } : { x: from.left, y: from.bottom, width: from.width, height: from.height };
  }

  $effect(trackPointer);
  $effect(() => {
    if (!opened) return;
    const signal = getAbortSignal();
    window.addEventListener('resize', place, { signal });
    // 一覧の中はスクロールできる。外側が動いてボタンの位置が変わったら閉じる。
    window.addEventListener('scroll', ({ target }) => target !== list && target instanceof Node && target.contains(list) && list.hidePopover(), { capture: true, signal });
  });

  /** 乗せた行だけを明るくし（フォーカスも移す）、その横の一覧を開き、ほかの行のものは閉じる。少し待つのは、開いた一覧へ斜めに動かす間に、通った行のものに変わらないように */
  function onpointerover({ target, clientX, clientY }: PointerEvent) {
    // キーで一覧が送られたときも、WebKit は止まっているマウスの下に来た行を知らせる。動いていなければ、キーで選んだ行を奪わない
    if (spot === `${clientX},${clientY}`) return;
    clearTimeout(hover);
    const button = (target as Element).closest('button');
    const row = button && rows(list).find((row) => row === button || opener(row) === button);
    if (!row) return;
    row.focus();
    hover = window.setTimeout(() => {
      if (button.popoverTargetElement) return button.click();
      const open = list.querySelector<HTMLElement>(':scope > :popover-open');
      // 「›」で開いた一覧へは、同じ行の名前の上を通って移ることがある
      if (open !== opener(row).popoverTargetElement) open?.hidePopover();
    }, 200);
  }

  function ontoggle({ newState }: ToggleEvent) {
    // マウスで開いた横の一覧は、まだどの行も選んでいない
    if (newState !== 'open' || (beside && list.previousElementSibling?.matches(':hover'))) return;
    const all = rows(list);
    // 自分の行だけを見る。閉じている横の一覧にも、選んでいる行がある
    (all.find((row) => row.matches('[aria-selected="true"], [aria-current]')) ?? all[0])?.focus();
  }

  function onbeforetoggle({ newState }: ToggleEvent) {
    opened = newState === 'open';
    if (opened) {
      onopen?.();
      before = document.activeElement;
      return place();
    }
    clearTimeout(hover);
    // 外を押して閉じたときと、横の一覧だけを閉じるときは、ブラウザがフォーカスを戻さない。開く前の所（横の一覧は、親の行）に戻す
    if (list.contains(document.activeElement)) ((beside ? parentRow() : before) as HTMLElement | null)?.focus();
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
    const buttons = rows(list);
    const now = buttons.findIndex((b) => b === document.activeElement);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    let next = -1;
    if (step) next = (now + step + buttons.length) % buttons.length;
    else if (event.key === 'Escape' || (beside && event.key === 'ArrowLeft')) list.hidePopover();
    else if (event.key === 'ArrowRight' && buttons[now] && opener(buttons[now]).popoverTargetElement) {
      const button = opener(buttons[now]);
      button.click();
      rows(button.popoverTargetElement!)[0]?.focus();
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

<div
  bind:this={list}
  {id}
  class={{ choice, beside, back }}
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
  onfocusin={({ relatedTarget }) => relatedTarget && !list.contains(relatedTarget as Node) && (before = relatedTarget as Element)}
  {onpointerover}
>
  {#each items as { label, detail, badge, meter, icon, onclick, selected, submenu, more, close, lined }, i}
    <button
      type="button"
      class={{ closable: close, split: more, lined }}
      popovertarget={submenu && `${id}-${i}`}
      popovertargetaction="show"
      aria-haspopup={submenu && 'menu'}
      role={choice ? 'option' : 'menuitem'}
      aria-selected={choice ? !!selected : undefined}
      aria-current={!choice && selected ? 'true' : undefined}
      onclick={() => {
        if (submenu) return;
        done();
        onclick?.();
      }}
    >
      {#if typeof icon === 'string'}<Icon name={icon} size={14} />{:else if icon && 'status' in icon}<StatusMark {...icon} size={14} />{:else if icon}<img src={icon.image} alt="" width="14" height="14" draggable="false" />{/if}
      {#if metered}<span class="meter">{#if meter}<Donut {...meter} />{/if}</span>{/if}
      <span class="label">{label}{#if detail}<small>{detail}</small>{/if}</span>
      {#if badge}<Badge text={badge} />{/if}
      {#if selected}<Icon name="check" size={12} />{/if}
      {#if submenu}<Icon name="chevron-right" size={12} />{/if}
    </button>
    {#if close}
      <!-- 押した行は消えるので、フォーカスを一覧に移しておく（閉じたときに、開く前の所へ戻せるように） -->
      <button
        type="button"
        class="close"
        tabindex="-1"
        aria-label={close.label}
        data-tooltip={close.label}
        onclick={(event) => {
          list.focus();
          close.onclick(event);
        }}
      >
        <Icon name="close" size={12} />
      </button>
    {/if}
    {#if more}
      <!-- キーボードでは、行の上で → を押す -->
      <button type="button" class="more" role="menuitem" tabindex="-1" aria-label={more.label} aria-haspopup="menu" popovertarget={`${id}-${i}`} popovertargetaction="show"><Icon name="chevron-right" size={12} /></button>
    {/if}
    {#if submenu || more}<MenuList id={`${id}-${i}`} label={more?.label ?? label} items={submenu ?? more!.items} beside {done} />{/if}
  {/each}
</div>

<style>
  div {
    --gap: var(--space-1);
    top: calc(var(--y) + var(--gap));
    left: var(--x);
    box-sizing: border-box;
    min-width: 224px;
    max-height: calc(100vh - 3 * var(--gap));
    overflow-y: auto;
    margin: 0;
    outline: none;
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

  /* 左に収まらないときだけ、右に出す */
  .back {
    translate: min(0px, max(-100% - var(--width), (100% + var(--width) + var(--gap) - var(--x)) * 9999)) min(0px, 100vh - 100% - var(--y) - var(--gap));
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

  .label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    display: block;
    overflow: hidden;
    color: var(--muted);
    font-size: var(--text-s);
    text-overflow: ellipsis;
  }

  .meter {
    flex: none;
    width: 14px;
  }

  .lined {
    border-block-start: 1px solid var(--line);
  }

  .closable {
    padding-inline-end: 32px;
  }

  /* すぐ上の行の、右端に重ねる */
  .close {
    position: absolute;
    display: grid;
    inset-inline-end: var(--space-2);
    place-items: center;
    width: 20px;
    height: 20px;
    margin-block-start: -23px;
    padding: 0;
    border-radius: var(--radius-s);
    color: var(--muted);
  }

  .split {
    padding-inline-end: 48px;
  }

  /* すぐ上の行の右端に、行と同じ高さで重ねる */
  .more {
    position: absolute;
    inset-inline-end: 0;
    justify-content: center;
    width: 36px;
    height: calc(1lh + 12px);
    padding: 0;
    border-inline-start: 1px solid var(--line);
    translate: 0 -100%;
  }

  .close:hover,
  .more:hover {
    background: var(--line);
    color: var(--fg);
  }

  /* 行の頭のアイコン */
  button:not(.close, .more) > :global(svg:first-child) {
    color: var(--muted);
  }

  /* 横の一覧を開いている行 */
  button:has(+ :global(:popover-open)),
  button:has(+ .more + :global(:popover-open)),
  button:not(.close, .more):hover,
  button:focus-visible,
  button:has(+ .close:hover, + .more:hover) {
    background: var(--raised);
  }
</style>
