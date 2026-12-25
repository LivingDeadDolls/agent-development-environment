<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import { listed } from '../../app/listed.ts';
  import { statesOf, stateLabel } from '../../app/state-label.ts';
  import SelectField from '../../components/SelectField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { TasksConfig } from '../../domain/config.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** タスクの整理の設定。 */
  const t = getTranslate();
  const settings = getSettings();
  const config = $derived(settings.config.tasks);
  const set = (change: Partial<TasksConfig>) => settings.set('tasks', change);
  /** 選べる日数。CLI で決めた、ほかの日数も出す */
  const days = $derived([...new Set([0, 3, 7, 14, 30, config.archive_after])].toSorted((a, b) => a - b));
</script>

<Section title={t('settings-section-tasks')}>
  <Row label={t('settings-archive-after')} detail={t('settings-archive-after-detail')}>
    <SelectField
      inline
      label={t('settings-archive-after')}
      bind:value={() => config.archive_after, (archive_after) => void set({ archive_after })}
      options={days.map((value) => ({ value, label: value ? t('settings-archive-after-days', { days: value }) : t('settings-archive-after-off') }))}
    />
  </Row>
  <Row label={t('settings-states')} detail={t('settings-states-detail')}>
    <ValueField label={t('settings-states')} value={listed(config.states)} placeholder={listed(statesOf([]).map((state) => stateLabel(t, state)))} commit={(text) => set({ states: text.split(/[、,]/) })} />
  </Row>
</Section>
