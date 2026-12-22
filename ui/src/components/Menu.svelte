<script lang="ts" module>
  export interface MenuItem {
    label: string;
    onclick: () => void;
  }
</script>

<script lang="ts">
  import IconButton from './IconButton.svelte';

  /** 「⋯」を押すと開くメニュー。外を押すか Escape で閉じる（popover の標準の動き）。 */
  let { label, items }: { label: string; items: MenuItem[] } = $props();
  const id = $props.id();

  let menu: HTMLDivElement;
  let at = $state({ x: 0, y: 0 });

  function place(event: ToggleEvent) {
    const button = menu.previousElementSibling?.getBoundingClientRect();
    if (event.newState === 'open' && button) at = { x: button.left, y: button.bottom };
  }

  function move(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const buttons = [...menu.querySelectorAll('button')];
    const now = buttons.findIndex((b) => b === document.activeElement);
    buttons[(now + step + buttons.length) % buttons.length].focus();
  }
</script>

<!-- 位置は開いたときに決めるので、「⋯」が動いたら閉じる -->
<svelte:window onscrollcapture={({ target }) => (target as Node).contains(menu) && menu.hidePopover()} />

<IconButton icon="more" {label} popovertarget={id} aria-haspopup="menu" />
<!-- ボタンのすぐ次に置く（位置をボタンから決める） -->
<div
  bind:this={menu}
  {id}
  popover="auto"
  role="menu"
  tabindex="-1"
  aria-label={label}
  style:--x="{at.x}px"
  style:--y="{at.y}px"
  onbeforetoggle={place}
  ontoggle={(event) => event.newState === 'open' && menu.querySelector('button')?.focus()}
  onkeydown={move}
>
  {#each items as { label, onclick } (label)}
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        menu.hidePopover();
        onclick();
      }}>{label}</button
    >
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
    /* 窓の下にはみ出す分だけ、上にずらす（100% は自分の高さ） */
    translate: 0 min(0px, calc(100vh - 100% - var(--y) - 2 * var(--gap)));
  }

  button {
    display: block;
    width: 100%;
    padding: 6px var(--space-3);
    outline: none;
    font-size: var(--text-m);
    text-align: start;
  }

  button:hover,
  button:focus-visible {
    background: var(--raised);
  }
</style>
