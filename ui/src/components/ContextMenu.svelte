<script lang="ts">
  import { onDestroy, type Snippet } from 'svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 中身を右クリックすると、その場所に開くメニュー。 */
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
    // 外で離すこともあるので、押している行だけが窓で受ける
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

  function open({ clientX, clientY }: MouseEvent) {
    // 押している間に開くと、離したときに「外を押した」とみなされて閉じる。キーボードや読み上げからは、押さずに届く
    if (!pressed) {
      cancel();
      return list.openAt(clientX, clientY);
    }
    opening = () => {
      opening = undefined;
      list.openAt(clientX, clientY);
    };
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
