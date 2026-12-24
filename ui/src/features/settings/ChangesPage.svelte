<script lang="ts">
  import { getFormat, getPlugins, getSettings, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { ChangesConfig } from '../../domain/config.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** ソース管理の設定。 */
  const t = getTranslate();
  const format = getFormat();
  const settings = getSettings();
  const plugins = getPlugins();
  const { changes } = $derived(settings.config);
  const { writers } = $derived(plugins);
  const writer = $derived(plugins.writer(settings.config));
  /** 選んでいないときに使うもの */
  const usual = $derived(plugins.writer({ ...settings.config, changes: { ...changes, writer: '' } }));
  const set = (change: Partial<ChangesConfig>) => settings.set('changes', change);

  /** 試した返事か、できなかった理由。まだなら null */
  let answer = $state.raw<{ text: string; failed: boolean } | null>(null);
  let trying = $state(false);
  async function attempt(name: string) {
    trying = true;
    answer = null;
    try {
      answer = { text: t('settings-writer-answer', { name, text: await plugins.port.write('Reply with the single word OK.') }), failed: false };
    } catch (e) {
      const { key, args } = toMessage(e);
      answer = { text: format(key, args), failed: true };
    }
    trying = false;
  }
</script>

<Section title={t('settings-section-diff')}>
  <Row label={t('settings-diff-colors')}>
    <SelectField
      inline
      label={t('settings-diff-colors')}
      bind:value={() => changes.colors, (colors) => void set({ colors })}
      options={[
        { value: 'green-red', label: t('settings-diff-green-red') },
        { value: 'blue-orange', label: t('settings-diff-blue-orange') },
      ]}
    />
  </Row>
</Section>
<Section title={t('settings-section-remote')}>
  <Row label={t('settings-fetch')} detail={t('settings-fetch-detail')}>
    <Switch label={t('settings-fetch')} checked={changes.fetch} onchange={(fetch) => void set({ fetch })} />
  </Row>
</Section>
<Section title={t('settings-section-writing')}>
  <Row label={t('settings-writer')} detail={writer ? t('settings-writer-detail', { name: writer.name }) : t('settings-writer-none')}>
    {#if writer}
      <div>
        <Button label={t('settings-writer-try')} size="small" disabled={trying} onclick={() => void attempt(writer.name)} />
        <SelectField
          inline
          label={t('settings-writer')}
          bind:value={() => (writers.some(({ id }) => id === changes.writer) ? changes.writer : ''), (chosen) => void set({ writer: chosen })}
          options={[{ value: '', label: t('settings-writer-auto', { name: usual?.name ?? '' }) }, ...writers.map(({ id, name }) => ({ value: id, label: name }))]}
        />
      </div>
    {/if}
  </Row>
  {#if trying || answer}<p class={{ failed: answer?.failed }} role="status">{answer?.text ?? t('settings-writer-trying')}</p>{/if}
  <Row label={t('settings-message-style')}>
    <SelectField
      inline
      label={t('settings-message-style')}
      bind:value={() => changes.message_style, (message_style) => void set({ message_style })}
      options={[
        { value: 'recent', label: t('settings-message-recent') },
        { value: 'conventional', label: t('settings-message-conventional') },
        { value: 'plain', label: t('settings-message-plain') },
      ]}
    />
  </Row>
  <Row label={t('settings-message-note')} detail={t('settings-message-note-detail')}>
    <ValueField label={t('settings-message-note')} value={changes.message_note} commit={(message_note) => set({ message_note })} />
  </Row>
</Section>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  p {
    margin: 0;
    padding: var(--space-3) var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: text;
  }

  .failed {
    color: var(--err);
  }
</style>
