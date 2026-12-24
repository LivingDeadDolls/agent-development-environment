<script lang="ts">
  import ValueField from '../../components/ValueField.svelte';
  import type { PlannedRow } from './planned.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** まだ中身の無い分類。項目は見えるが、変えられない。 */
  let { rows }: { rows: PlannedRow[] } = $props();
</script>

<Section>
  {#each rows as { label, detail, example } (label)}
    <Row {label} {detail}><ValueField {label} value="" placeholder={example} disabled commit={async () => {}} /></Row>
  {/each}
</Section>
