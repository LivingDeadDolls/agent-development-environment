<script lang="ts">
  import { pieces, type Mark } from '../domain/find.ts';

  /** 探して合った所を目立たせた文字。shift は、marks が数え始める所（パスの中の名前だけを出すとき）。 */
  let { text, marks, shift = 0 }: { text: string; marks: Mark[]; shift?: number } = $props();
</script>

{#each pieces(text, marks, shift) as piece, i (i)}{#if piece.hit}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}

<style>
  mark {
    background: var(--match);
    color: inherit;
  }
</style>
