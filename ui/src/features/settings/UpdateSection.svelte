<script lang="ts">
  import { getFormat, getHost, getSettings, getTranslate, getUpdates } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Switch from '../../components/Switch.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 今の版と、新しい版の確認。 */
  const t = getTranslate();
  const format = getFormat();
  const settings = getSettings();
  const updates = getUpdates();
  const version = getHost().version();
  const detail = $derived.by(() => {
    if (!updates.possible) return t('settings-update-unavailable');
    if (updates.found) return t('update-found', { version: updates.found });
    return updates.result ? format(updates.result.key, updates.result.args) : undefined;
  });
</script>

<Section title={t('settings-section-update')}>
  <Row label={t('settings-version')} {detail}>
    <span>{#await version then version}{version}{/await}</span>
    {#if updates.found}
      <Button label={t('update-open')} size="small" primary onclick={() => (updates.asking = true)} />
    {:else}
      <Button label={updates.checking ? t('update-checking') : t('settings-update-check')} size="small" busy={updates.checking} disabled={!updates.possible} onclick={updates.check} />
    {/if}
  </Row>
  <Row label={t('settings-update-auto')} detail={t('settings-update-auto-detail')}>
    <Switch label={t('settings-update-auto')} checked={updates.possible && settings.config.general.check_updates} disabled={!updates.possible} onchange={(check_updates) => void settings.set('general', { check_updates })} />
  </Row>
</Section>

<style>
  span {
    margin-inline-end: var(--space-3);
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
