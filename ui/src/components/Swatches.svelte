<script lang="ts">
  /** 色の見本を並べたもの。名前は隣に出すので、読み上げない。 */
  let { colors }: { colors: string[] } = $props();
</script>

<div aria-hidden="true">
  {#each colors as color, i (i)}<i style:background={color}></i>{/each}
</div>

<style>
  div {
    display: flex;
    flex: none;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
  }

  i {
    width: 10px;
    height: 14px;
  }
</style>
