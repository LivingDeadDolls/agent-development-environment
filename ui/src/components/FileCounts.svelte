<script lang="ts">
  /** 足した行と、消した行の数。分からないものは出さない。 */
  let { added, deleted }: { added: number | null; deleted: number | null } = $props();
</script>

{#if added || deleted}
  <span>
    {#if added}<span class="added">+{added}</span>{/if}
    {#if deleted}<span class="deleted">−{deleted}</span>{/if}
  </span>
{/if}

<style>
  span {
    display: flex;
    flex: none;
    gap: var(--space-1);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .added {
    color: var(--added);
  }

  .deleted {
    color: var(--deleted);
  }
</style>
