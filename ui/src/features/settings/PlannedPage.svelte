<script lang="ts">
  import type { PlannedRow } from './planned.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** まだ中身の無い分類。項目は見えるが、変えられない。 */
  let { rows }: { rows: PlannedRow[] } = $props();
</script>

<Section>
  {#each rows as { label, keys } (label)}
    <Row {label}><kbd>{keys}</kbd></Row>
  {/each}
</Section>
