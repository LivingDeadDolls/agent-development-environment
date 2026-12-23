<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { PlannedSection } from './planned.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** まだ中身の無い分類。項目は見えるが、変えられない。 */
  let { sections }: { sections: PlannedSection[] } = $props();
  const t = getTranslate();
</script>

{#each sections as { title, rows }, i (i)}
  <Section {title}>
    {#each rows as { label, detail, on, choice, example, button, keys, perProject } (label)}
      <Row {label} {detail} tag={perProject ? t('settings-per-project') : undefined}>
        {#if on !== undefined}<Switch {label} checked={on} disabled />{/if}
        {#if choice}<SelectField inline disabled {label} value={choice} options={[{ value: choice, label: choice }]} />{/if}
        {#if example}<ValueField {label} value="" placeholder={example} disabled commit={async () => {}} />{/if}
        {#if button}<Button label={button} size="small" disabled />{/if}
        {#if keys}<kbd>{keys}</kbd>{/if}
      </Row>
    {/each}
  </Section>
{/each}

<style>
  kbd {
    padding: 2px var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    background: var(--raised);
    font: inherit;
    font-size: var(--text-m);
  }
</style>
