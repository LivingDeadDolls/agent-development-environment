<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getPages, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { BrowserConfig } from '../../domain/config.ts';
  import type { AllowedSite } from '../../domain/page.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** アプリの中のブラウザーの設定。 */
  const t = getTranslate();
  const attempt = getAttempt();
  const settings = getSettings();
  const { port } = getPages();
  const browser = $derived(settings.config.browser);
  const profiles = $derived(Object.entries(browser.profiles));
  const set = (change: Partial<BrowserConfig>) => settings.set('browser', change);

  /** 検索サービス。値は、検索の URL */
  const services = $derived([
    { value: 'https://www.google.com/search?q=%s', label: t('search-google') },
    { value: 'https://www.bing.com/search?q=%s', label: t('search-bing') },
    { value: 'https://duckduckgo.com/?q=%s', label: t('search-duckduckgo') },
    { value: 'https://search.yahoo.co.jp/search?p=%s', label: t('search-yahoo-japan') },
    { value: 'https://search.brave.com/search?q=%s', label: t('search-brave') },
    { value: 'https://www.ecosia.org/search?q=%s', label: t('search-ecosia') },
  ]);
  const known = $derived(services.some(({ value }) => value === browser.search));
  /** 一覧に無いものを、自分で書く */
  let custom = $state(false);

  let error = $state<string | null>(null);
  const act = async (what: () => Promise<unknown>) => void (error = await attempt(what));
  /** 消してよいか確かめているもの。profile が空なら、標準のもの */
  let asking = $state.raw<{ what: 'clear' | 'remove'; profile: string; name: string } | null>(null);
  let sites = $state.raw<AllowedSite[]>([]);
  const load = async () => void (sites = await port.sites());
  onMount(() => void act(load));
</script>

{#if error}<p role="alert">{error}</p>{/if}
<Section>
  <Row label={t('settings-browser-search')}>
    <div>
      <SelectField
        inline
        label={t('settings-browser-search')}
        bind:value={() => (known && !custom ? browser.search : ''), (search) => ((custom = !search), search && void set({ search }))}
        options={[...services, { value: '', label: t('settings-browser-search-other') }]}
      />
      {#if custom || !known}<ValueField label={t('settings-browser-search-url')} value={browser.search} commit={(search) => set({ search })} />{/if}
    </div>
  </Row>
  <Row label={t('settings-browser-home')}>
    <ValueField label={t('settings-browser-home')} value={browser.home} placeholder={t('settings-browser-home-default')} commit={(home) => set({ home })} />
  </Row>
  <Row label={t('settings-browser-zoom')} detail={t('settings-browser-zoom-detail')}>
    <ValueField label={t('settings-browser-zoom')} type="number" min={25} max={500} step={5} unit={t('settings-unit-percent')} value={browser.zoom} commit={(zoom) => set({ zoom: zoom ? Math.round(Number(zoom)) : browser.zoom })} />
  </Row>
</Section>
<Section title={t('settings-section-links')}>
  <Row label={t('settings-browser-links')} detail={t('settings-browser-links-detail')}>
    <SelectField
      inline
      label={t('settings-browser-links')}
      bind:value={() => browser.links, (links) => void set({ links })}
      options={[
        { value: 'outside', label: t('settings-browser-links-outside') },
        { value: 'tab', label: t('settings-browser-links-tab') },
        { value: 'split', label: t('settings-browser-links-split') },
      ]}
    />
  </Row>
  <Row label={t('settings-browser-link-menu')} detail={t('settings-browser-link-menu-detail')}>
    <Switch label={t('settings-browser-link-menu')} checked={browser.link_menu} onchange={(link_menu) => set({ link_menu })} />
  </Row>
  <Row label={t('settings-browser-link-preview')} detail={t('settings-browser-link-preview-detail')}>
    <Switch label={t('settings-browser-link-preview')} checked={browser.link_preview} onchange={(link_preview) => set({ link_preview })} />
  </Row>
</Section>
<Section title={t('settings-section-profiles')}>
  {#if profiles.length}
    <Row label={t('settings-browser-profile')}>
      <SelectField
        inline
        label={t('settings-browser-profile')}
        bind:value={() => browser.profile, (profile) => void set({ profile })}
        options={[{ value: '', label: t('settings-browser-profile-usual') }, ...profiles.map(([value, label]) => ({ value, label }))]}
      />
    </Row>
  {/if}
  <Row label={t('settings-browser-profile-add')} detail={t('settings-browser-profile-add-detail')}>
    <Button label={t('settings-browser-profile-add-submit')} size="small" onclick={() => void act(() => port.addProfile(t('settings-browser-profile-new', { number: profiles.length + 1 })))} />
  </Row>
  {#each profiles as [id, name] (id)}
    <Row label={name} item={id}>
      <div>
        <ValueField label={t('settings-browser-profile-name')} value={name} commit={(typed) => act(() => port.renameProfile(id, typed || name))} />
        <Button label={t('settings-browser-clear-submit')} size="small" onclick={() => (asking = { what: 'clear', profile: id, name })} />
        <Button label={t('settings-browser-profile-remove')} size="small" onclick={() => (asking = { what: 'remove', profile: id, name })} />
      </div>
    </Row>
  {/each}
  <Row label={t('settings-browser-clear')} detail={t('settings-browser-clear-detail')}>
    <Button label={t('settings-browser-clear-submit')} size="small" onclick={() => (asking = { what: 'clear', profile: '', name: t('settings-browser-profile-usual') })} />
  </Row>
</Section>
<Section title={t('settings-section-automation')}>
  <Row label={t('settings-browser-automation')} detail={t('settings-browser-automation-detail')}>
    <Switch label={t('settings-browser-automation')} checked={browser.automation} onchange={(automation) => set({ automation })} />
  </Row>
</Section>
{#if sites.length}
  <Section title={t('settings-section-sites')}>
    {#each sites as { site, allows } (site)}
      <Row label={site} item={site} detail={Object.entries(allows).map(([name, on]) => t(on ? 'page-allowed' : 'page-refused', { what: name })).join(', ')}>
        <Button
          label={t('settings-browser-site-forget')}
          size="small"
          onclick={() =>
            void act(async () => {
              await port.forgetSite(site);
              await load();
            })}
        />
      </Row>
    {/each}
  </Section>
{/if}
{#if asking}
  <Dialog
    title={asking.what === 'clear' ? t('settings-browser-clear-title', { name: asking.name }) : t('settings-browser-profile-remove-title', { name: asking.name })}
    submit={asking.what === 'clear' ? t('settings-browser-clear-submit') : t('settings-browser-profile-remove')}
    cancel={t('dialog-cancel')}
    danger
    run={() => attempt(() => (asking!.what === 'clear' ? port.clear(asking!.profile) : port.removeProfile(asking!.profile)))}
    onClose={() => (asking = null)}
  >
    <p>{t('settings-browser-clear-warning')}</p>
  </Dialog>
{/if}

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
  }

  p {
    margin: 0;
    font-size: var(--text-m);
    line-height: 1.6;
  }

  p[role='alert'] {
    margin-block-end: var(--space-4);
    color: var(--err);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
