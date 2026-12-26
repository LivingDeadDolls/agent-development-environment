<script lang="ts">
  import { onDestroy, type Snippet } from 'svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 中身を右クリックすると、その場所に開くメニュー。items が空なら、何も起きない。 */
  let { label, items, children }: { label: string; items: MenuItem[]; children: Snippet } = $props();
  const id = $props.id();
  let list: MenuList;
  let pressed = false;
  /** 離したら開くメニュー。続けて届く click を止めるため、開くまで残す */
  let opening: (() => void) | undefined;
  let timer = 0;

  function press() {
    cancel();
    pressed = true;
    // 外で離すこともあるので、押している間だけ窓で受ける
    addEventListener('pointerup', release, true);
    addEventListener('pointercancel', cancel, true);
  }

  function release() {
    pressed = false;
    removeEventListener('pointerup', release, true);
    removeEventListener('pointercancel', cancel, true);
    if (opening) timer = window.setTimeout(opening);
  }

  function cancel() {
    if (opening) clearTimeout(timer);
    opening = undefined;
    if (pressed) release();
  }
  onDestroy(cancel);

  /** 中身が右クリックを自分で受け取ったときは、これで開く */
  export function open({ clientX, clientY }: MouseEvent) {
    const show = () => {
      cancel();
      if (items.length) list.openAt(clientX, clientY);
    };
    // 押している間に開くと、離したときに「外を押した」とみなされて閉じる。キーボードや読み上げからは、押さずに届く
    if (pressed) opening = show;
    else show();
  }
</script>

<!--
  pointerdown は capture で受ける（中の要素が伝わりを止めても、押していることが分かるように）。
  click は、メニューを開く途中のものを中身に渡さない（Ctrl+クリックでは、WebKit が contextmenu の後に click も出す）
-->
<div role="presentation" onmousedown={(event) => (event.button === 2 || event.ctrlKey) && event.preventDefault()} onpointerdowncapture={press} oncontextmenu={open} onclickcapture={(event) => opening && event.stopPropagation()}>
  {@render children()}
</div>
<MenuList bind:this={list} {id} {label} {items} />

<style>
  div {
    display: contents;
  }
</style>
