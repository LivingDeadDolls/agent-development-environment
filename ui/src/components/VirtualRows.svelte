<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';
  import type { HTMLAttributes } from 'svelte/elements';

  /** 同じ高さの行の一覧。何万行あっても遅くならないように、見えている分だけを描く。スクロールする枠も受け持つ。 */
  interface Props extends Omit<HTMLAttributes<HTMLDivElement>, 'children' | 'class' | 'style'> {
    rows: T[];
    /** 1 行の高さ（px） */
    height: number;
    row: Snippet<[row: T, index: number]>;
  }
  let { rows, height, row, ...rest }: Props = $props();
  /** 見えている所の前後に、余分に描く行の数 */
  const SPARE = 10;
  let box: HTMLDivElement;
  let top = $state(0);
  let size = $state(0);
  const first = $derived(Math.max(0, Math.floor(top / height) - SPARE));
  const shown = $derived(rows.slice(first, Math.ceil((top + size) / height) + SPARE));

  /** 行が見えるように、要る分だけ送る。 */
  export function reveal(index: number) {
    const at = index * height;
    if (at < box.scrollTop) box.scrollTop = at;
    else if (at + height > box.scrollTop + box.clientHeight) box.scrollTop = at + height - box.clientHeight;
  }

  /** 1 画面に入る行の数 */
  export const page = () => Math.max(1, Math.floor(size / height) - 1);

  export const focus = () => box.focus();
</script>

<div bind:this={box} class="box" bind:clientHeight={size} onscroll={({ currentTarget }) => (top = currentTarget.scrollTop)} {...rest}>
  <div class="all" role="presentation" style:height="{rows.length * height}px">
    <div class="shown" role="presentation" style:top="{first * height}px">
      {#each shown as one, i (first + i)}{@render row(one, first + i)}{/each}
    </div>
  </div>
</div>

<style>
  .box {
    flex: 1;
    overflow: auto;
    min-height: 0;
    outline: none;
  }

  .all {
    position: relative;
  }

  .shown {
    position: absolute;
    inset-inline: 0;
  }
</style>
