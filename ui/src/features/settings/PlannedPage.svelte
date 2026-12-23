<script lang="ts">
  import ValueField from '../../components/ValueField.svelte';
  import type { PlannedRow } from './planned.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** まだ中身の無い分類。項目は見えるが、変えられない。 */
  let { rows }: { rows: PlannedRow[] } = $props();
</script>

<Section>
  {#each rows as { label, detail, example, keys } (label)}
    <Row {label} {detail}>
      {#if example}<ValueField {label} value="" placeholder={example} disabled commit={async () => {}} />{/if}
      {#if keys}<kbd>{keys}</kbd>{/if}
    </Row>
  {/each}
</Section>
