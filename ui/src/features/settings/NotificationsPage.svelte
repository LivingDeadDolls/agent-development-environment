<script lang="ts">
  import { getHost, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import type { NotificationsConfig } from '../../domain/config.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 通知の設定。 */
  const t = getTranslate();
  const host = getHost();
  const settings = getSettings();
  const config = $derived(settings.config.notifications);
  const set = (change: Partial<NotificationsConfig>) => settings.set('notifications', change);
</script>

{#snippet toggle(label: string, checked: boolean, onchange: (on: boolean) => void, detail?: string)}
  <Row {label} {detail}><Switch {label} {checked} {onchange} /></Row>
{/snippet}

<Section title={t('settings-section-notice-what')}>
  {@render toggle(t('tab-blocked'), config.blocked, (blocked) => void set({ blocked }))}
  {@render toggle(t('tab-done'), config.done, (done) => void set({ done }))}
  {@render toggle(t('tab-error'), config.error, (error) => void set({ error }))}
</Section>
<Section title={t('settings-section-notice-how')}>
  <Row label={t('settings-notice-active')}>
    <SelectField
      inline
      label={t('settings-notice-active')}
      bind:value={() => config.active, (active) => void set({ active })}
      options={[
        { value: 'app', label: t('settings-notice-in-app') },
        { value: 'system', label: t('settings-notice-system') },
        { value: 'both', label: t('settings-notice-both') },
        { value: 'off', label: t('settings-notice-off') },
      ]}
    />
  </Row>
  <Row label={t('settings-notice-inactive')}>
    <SelectField
      inline
      label={t('settings-notice-inactive')}
      bind:value={() => config.inactive, (inactive) => void set({ inactive })}
      options={[
        { value: 'system', label: t('settings-notice-system') },
        { value: 'off', label: t('settings-notice-off') },
      ]}
    />
  </Row>
  {@render toggle(t('settings-notice-sound'), config.sound, (sound) => void set({ sound }))}
  {@render toggle(t('settings-notice-content'), config.content, (content) => void set({ content }), t('settings-notice-content-detail'))}
  {@render toggle(t('settings-notice-badge'), config.badge, (badge) => void set({ badge }))}
</Section>
<Section>
  <Row label={t('settings-notice-allow')}><Button label={t('settings-notice-allow-open')} size="small" tabindex={0} onclick={host.openNoticeSettings} /></Row>
</Section>
