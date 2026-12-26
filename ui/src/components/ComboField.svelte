<script lang="ts" module>
  export interface Option {
    value: string;
    /** 右に薄く出す補足 */
    detail?: string;
  }
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons.ts';
  import Spinner from './Spinner.svelte';

  /**
   * 見出しの付いた、打ち込むか候補から選ぶ欄。候補に無いものも、打ったとおりに使える。
   * 押して開くと、全部を選んだ状態にする（そのまま打つと、入っていたものと替わる）。
   * onopen は、候補を開いたときに呼ばれる。note は、候補の下に出す短い文。loading は、候補を調べている途中（note の前に、回る印を出す）。
   * inline は、見出しを出さずに行の右端に置く小さなもの（label は読み上げの名前）。commit は、選んだときと、打って離れたときに呼ばれる。
   * wide は、inline を幅いっぱいにしたもの（ValueField の wide と同じ）。
   */
  interface Props {
    label: string;
    value: string;
    options: Option[];
    placeholder?: string;
    icon?: IconName;
    inline?: boolean;
    wide?: boolean;
    commit?: (value: string) => void;
    onopen?: () => void;
    note?: string;
    loading?: boolean;
    disabled?: boolean;
  }
  let { label, value = $bindable(), options, placeholder, icon, inline = false, wide = false, commit, onopen, note, loading = false, disabled = false }: Props = $props();
  const id = $props.id();
  /** 一度に並べる数。多いと、開くのが遅い。続きは、打って絞る */
  const MOST = 50;
  let input: HTMLInputElement;
  let list: HTMLDivElement;
  let open = $state(false);
  /** 開いてから打った。打つまでは、選び直せるように、全部を並べる */
  let typed = $state(false);
  /** 矢印キーで選んでいる行 */
  let active = $state(-1);
  let at = $state({ x: 0, y: 0, width: 0, height: 0 });
  const shown = $derived(options.filter((option) => !typed || option.value.toLowerCase().includes(value.trim().toLowerCase())).slice(0, MOST));

  function place() {
    const { left: x, bottom: y, width, height } = input.getBoundingClientRect();
    at = { x, y, width, height };
  }

  function show(byTyping = false) {
    typed = byTyping;
    active = -1;
    if (open) return;
    place();
    open = true;
    list.showPopover();
    onopen?.();
  }

  function hide() {
    if (!open) return;
    open = false;
    list.hidePopover();
  }

  function choose(option: Option) {
    value = option.value;
    hide();
    commit?.(option.value);
  }

  async function onkeydown(event: KeyboardEvent) {
    // 日本語の変換の途中
    if (event.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      if (!open) return show();
      active = active < 0 ? (step > 0 ? 0 : shown.length - 1) : (active + step + shown.length) % shown.length;
      await tick();
      return list.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
    }
    if (!open || !['Enter', 'Escape'].includes(event.key)) return;
    // Enter で送信したり、Escape で下のダイアログまで閉じたりしないように
    if (event.key === 'Escape' || shown[active]) event.preventDefault();
    if (event.key === 'Enter' && shown[active]) return choose(shown[active]);
    hide();
    if (event.key === 'Enter') commit?.(value);
  }
</script>

<!-- 位置は開いたときに決めるので、スクロールで欄が動いたら閉じる -->
<svelte:window onresize={place} onscrollcapture={({ target }) => target !== list && (target as Node).contains(list) && hide()} />
<div class={["field", { inline, wide }]}>
  <label for={id} hidden={inline}>{label}</label>
  <!-- 打ったとおりに入れる（macOS は、先頭を大文字にしたり綴りを直したりする） -->
  <span class="box">
    {#if icon}<Icon name={icon} size={14} />{/if}<input
      {id}
      bind:this={input}
      bind:value
      {placeholder}
      {disabled}
      role="combobox"
      aria-autocomplete="list"
      aria-expanded={open}
      aria-controls="{id}-list"
      aria-activedescendant={shown[active] && `${id}-${active}`}
      autocomplete="off"
      autocapitalize="off"
      autocorrect="off"
      spellcheck={false}
      onclick={() => {
        if (!open) input.select();
        show();
      }}
      oninput={() => show(true)}
      onblur={() => {
        hide();
        commit?.(value);
      }}
      {onkeydown}
    />
  </span>
</div>
<div
  id="{id}-list"
  bind:this={list}
  class={['list', { empty: !shown.length && !note }]}
  popover="manual"
  role="listbox"
  aria-label={label}
  style:--x="{at.x}px"
  style:--y="{at.y}px"
  style:--width="{at.width}px"
  style:--height="{at.height}px"
>
  {#if open}
    {#each shown as option, i (option.value)}
      <!-- 押しても、入力欄からキーボードを奪わない -->
      <button type="button" id="{id}-{i}" role="option" tabindex="-1" aria-selected={i === active} onpointerdown={(event) => event.preventDefault()} onclick={() => choose(option)}>
        <span>{option.value}</span>{#if option.detail}<small>{option.detail}</small>{/if}
      </button>
    {/each}
    {#if note}<p role="status">{#if loading}<Spinner />{/if}{note}</p>{/if}
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* 横に広げない。広げると、見出しの右の余白を押しても、欄に入る */
  label {
    align-self: flex-start;
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
  }

  .box {
    position: relative;
    display: grid;
    color: var(--muted);
  }

  .box > :global(svg) {
    position: absolute;
    top: 50%;
    left: var(--space-3);
    translate: 0 -50%;
    pointer-events: none;
  }

  .box > :global(svg + input) {
    padding-inline-start: calc(2 * var(--space-3) + 10px);
  }

  input {
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    background: var(--bg);
    color: var(--fg);
    font: inherit;
    font-size: var(--text-xl);
    line-height: 1.5;
  }

  input:focus {
    border-color: var(--focus);
  }

  .box:has(:disabled) {
    opacity: 0.4;
  }

  /* ValueField とそろえる */
  .inline input {
    box-sizing: border-box;
    width: 200px;
    max-width: 100%;
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-m);
    line-height: normal;
  }

  .wide input {
    width: 100%;
    padding: var(--space-2) var(--space-3);
  }

  .list {
    --gap: var(--space-1);
    top: calc(var(--y) + var(--gap));
    left: var(--x);
    box-sizing: border-box;
    width: var(--width);
    max-height: min(260px, max(100vh - var(--y), var(--y) - var(--height)) - 2 * var(--gap));
    overflow-y: auto;
    margin: 0;
    padding: var(--space-1) 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--fg);
    /* 下に収まらないときだけ、欄の上に出す（MenuList の choice と同じ計算） */
    translate: 0 max(-100% - var(--height) - 2 * var(--gap), min(0px, (100vh - 100% - var(--y) - 2 * var(--gap)) * 9999));
  }

  p {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    margin: 0;
    padding: 6px var(--space-3);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .empty {
    visibility: hidden;
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    width: 100%;
    padding: 6px var(--space-3);
    font-size: var(--text-m);
    text-align: start;
  }

  span {
    flex: 1;
  }

  span,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    flex-shrink: 2;
    color: var(--muted);
    font-size: inherit;
  }

  button:hover,
  button[aria-selected='true'] {
    background: var(--raised);
  }
</style>
