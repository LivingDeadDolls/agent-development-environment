<script lang="ts">
  import type { Snippet } from 'svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 中身を右クリックすると、その場所に開くメニュー。items が空なら、何も起きない。 */
  let { label, items, children }: { label: string; items: MenuItem[]; children: Snippet } = $props();
  const id = $props.id();
  let list: MenuList;
  let pressed = false;
  /** 押してから、離してメニューを開くまでの間 */
  let opening = false;

  /** 中身が右クリックを自分で受け取ったときは、これで開く */
  export function open({ clientX, clientY }: MouseEvent) {
    const show = () => {
      opening = false;
      if (items.length) list.openAt(clientX, clientY);
    };
    // 押している間に開くと、離したときに「外を押した」とみなされて閉じる。キーボードや読み上げからは、押さずに届く
    opening = pressed;
    if (pressed) addEventListener('pointerup', () => setTimeout(show), { once: true });
    else show();
  }
</script>

<svelte:window onpointerupcapture={() => (pressed = false)} onpointercancelcapture={() => (pressed = false)} />

<!--
  pointerdown は capture で受ける（中の要素が伝わりを止めても、押していることが分かるように）。
  click は、メニューを開く途中のものを中身に渡さない（Ctrl+クリックでは、WebKit が contextmenu の後に click も出す）
-->
<div role="presentation" onmousedown={(event) => (event.button === 2 || event.ctrlKey) && event.preventDefault()} onpointerdowncapture={() => (pressed = true)} oncontextmenu={open} onclickcapture={(event) => opening && event.stopPropagation()}>
  {@render children()}
</div>
<MenuList bind:this={list} {id} {label} {items} />

<style>
  div {
    display: contents;
  }
</style>
