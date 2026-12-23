<script lang="ts" module>
  import type { IconName } from './icons.ts';

  export interface MenuItem {
    label: string;
    icon?: IconName;
    onclick: () => void;
    /** 選ぶ欄で、今選んでいるもの */
    selected?: boolean;
  }
</script>

<script lang="ts">
  import { findTyped } from '../domain/find-typed.ts';
  import Icon from './Icon.svelte';

  /**
   * 押すと開く一覧。開くボタン（popovertarget に id を渡す）のすぐ次に置くか、openAt で開く。外を押すか Escape で閉じる。
   * choice は、1 つを選ぶ欄の一覧。ボタンの真下に同じ幅で開き、打った文字で始まる行へ移れる。
   */
  let { id, label, items, choice = false }: { id: string; label: string; items: MenuItem[]; choice?: boolean } = $props();

  let list: HTMLDivElement;
  let at = $state({ x: 0, y: 0, width: 0, height: 0 });
  /** 続けて打った文字。間が空いたら、打ち直しとみなす */
  let typed = '';
  let timer = 0;

  /** openAt で開いた場所。無ければ、ボタンの下に出す */
  let point: DOMRect | null = null;

  export function openAt(x: number, y: number) {
    point = new DOMRect(x, y);
    list.showPopover();
  }

  function place() {
    const from = point ?? list.previousElementSibling?.getBoundingClientRect();
    if (from) at = { x: from.left, y: from.bottom, width: from.width, height: from.height };
  }

  function onkeydown(event: KeyboardEvent) {
    const buttons = [...list.querySelectorAll('button')];
    const now = buttons.findIndex((b) => b === document.activeElement);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    let next = -1;
    if (step) next = (now + step + buttons.length) % buttons.length;
    else if (event.key === 'Escape') list.hidePopover();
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
<svelte:window onresize={place} onscrollcapture={({ target }) => target !== list && (target as Node).contains(list) && list.hidePopover()} />

<div
  bind:this={list}
  {id}
  class={{ choice }}
  popover="auto"
  role={choice ? 'listbox' : 'menu'}
  tabindex="-1"
  aria-label={label}
  style:--x="{at.x}px"
  style:--y="{at.y}px"
  style:--width="{at.width}px"
  style:--height="{at.height}px"
  onbeforetoggle={(event) => event.newState === 'open' && place()}
  ontoggle={(event) => event.newState === 'open' && (list.querySelector<HTMLElement>('[aria-selected="true"]') ?? list.querySelector('button'))?.focus()}
  {onkeydown}
>
  {#each items as { label, icon, onclick, selected }}
    <button
      type="button"
      role={choice ? 'option' : 'menuitem'}
      aria-selected={choice ? !!selected : undefined}
      onclick={() => {
        list.hidePopover();
        onclick();
      }}
    >
      {#if icon}<Icon name={icon} size={14} />{/if}
      <span>{label}</span>
      {#if selected}<Icon name="check" size={12} />{/if}
    </button>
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

  button:hover,
  button:focus-visible {
    background: var(--raised);
  }
</style>
