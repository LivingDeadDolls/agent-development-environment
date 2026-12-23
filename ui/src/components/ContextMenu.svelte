<script lang="ts">
  import type { Snippet } from 'svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 中身を右クリックすると、その場所に開くメニュー。 */
  let { label, items, children }: { label: string; items: MenuItem[]; children: Snippet } = $props();
  const id = $props.id();
  let list: MenuList;
  let pressed = false;

  function open({ clientX, clientY }: MouseEvent) {
    const show = () => list.openAt(clientX, clientY);
    // 押している間に開くと、離したときに「外を押した」とみなされて閉じる。キーボードや読み上げからは、押さずに届く
    if (pressed) addEventListener('pointerup', () => setTimeout(show), { once: true });
    else show();
  }
</script>

<svelte:window onpointerupcapture={() => (pressed = false)} onpointercancelcapture={() => (pressed = false)} />

<!-- capture: 中の要素が伝わりを止めても（タブの閉じるボタン）、押していることが分かるように。Ctrl+クリックは右クリックなので、続けて届く click を中身に渡さない -->
<div role="presentation" onpointerdowncapture={() => (pressed = true)} oncontextmenu={open} onclickcapture={(event) => event.ctrlKey && event.stopPropagation()}>
  {@render children()}
</div>
<MenuList bind:this={list} {id} {label} {items} />

<style>
  div {
    display: contents;
  }
</style>
