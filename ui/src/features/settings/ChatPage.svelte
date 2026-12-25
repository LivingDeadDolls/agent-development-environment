<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import SelectField from '../../components/SelectField.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 会話の設定。 */
  const t = getTranslate();
  const settings = getSettings();
  const config = $derived(settings.config.chat);
</script>

<Section>
  <Row label={t('settings-chat-follow-up')} detail={t('settings-chat-follow-up-detail')}>
    <SelectField
      inline
      label={t('settings-chat-follow-up')}
      bind:value={() => config.follow_up, (follow_up) => void settings.set('chat', { follow_up })}
      options={[
        { value: 'queue', label: t('settings-chat-follow-up-queue') },
        { value: 'steer', label: t('settings-chat-follow-up-steer') },
      ]}
    />
  </Row>
</Section>
