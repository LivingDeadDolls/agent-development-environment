<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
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
  <Row label={t('settings-chat-suggest')} detail={t('settings-chat-suggest-detail')}>
    <Switch label={t('settings-chat-suggest')} checked={config.suggest} onchange={(suggest) => void settings.set('chat', { suggest })} />
  </Row>
  <Row label={t('settings-chat-after-limit')}>
    <Switch label={t('settings-chat-after-limit')} checked={config.continue_after_limit} onchange={(continue_after_limit) => void settings.set('chat', { continue_after_limit })} />
  </Row>
  <Row label={t('settings-chat-after-restart')}>
    <Switch label={t('settings-chat-after-restart')} checked={config.continue_after_restart} onchange={(continue_after_restart) => void settings.set('chat', { continue_after_restart })} />
  </Row>
</Section>
