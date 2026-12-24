<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import type { CustomTheme, Importable } from '../../domain/config.ts';
  import type { MessageCall } from '../../domain/messages.gen.ts';
  import { ITEMS } from './items.ts';
  import Row from './Row.svelte';

  /** ほかのターミナルの設定を取り込む行。取り込む前に、何が変わるかを見せる。 */
  const t = getTranslate();
  const settings = getSettings();
  const attempt = getAttempt();

  let all = $state.raw<Importable[]>([]);
  /** 取り込むか確かめているもの */
  let asking = $state.raw<string | null>(null);
  const apps = $derived([...new Map(all.map(({ app, title }) => [app, title]))]);
  const rows = $derived(all.filter(({ app }) => app === asking));

  // 見つからなければ、何も無いのと同じ
  onMount(() => void settings.importable().then((found) => (all = found)).catch(() => {}));

  const label = (key: string) => {
    const found = ITEMS.find(([, , item]) => item === key);
    return found ? t(...([found[1]] as MessageCall)) : t('settings-theme');
  };
  const shown = (value: unknown) => {
    if (typeof value === 'boolean') return value ? t('settings-on') : t('settings-off');
    const shape = { block: t('settings-cursor-block'), bar: t('settings-cursor-bar'), underline: t('settings-cursor-underline') }[String(value)];
    return shape ?? (Array.isArray(value) ? value.join(' ') : String(value));
  };
  /** 配色の見本。ターミナルの背景・文字・16 色 */
  const swatches = ({ colors }: CustomTheme) => ['panel', 'text', ...Object.keys(colors).filter((name) => !['panel', 'text', 'background', 'raised', 'line', 'muted'].includes(name))].map((name) => colors[name]);
</script>

<Row label={t('settings-import')} detail={apps.length ? undefined : t('settings-import-none')}>
  <div class="apps">
    {#each apps as [app, title] (app)}<Button size="small" label={title} onclick={() => (asking = app)} />{/each}
  </div>
</Row>
{#if asking}
  {const app = $derived(asking)}
  <Dialog title={t('settings-import-title', { app: rows[0]?.title ?? '' })} submit={t('settings-import-submit')} cancel={t('dialog-cancel')} run={() => attempt(() => settings.import(app))} onClose={() => (asking = null)}>
    <dl>
      {#each rows as { key, value } (key)}
        <dt>{label(key)}</dt>
        {#if key.startsWith('themes.')}
          {const theme = $derived(value as CustomTheme)}
          <dd>
            {theme.title}
            <span class="colors" aria-hidden="true">
              {#each swatches(theme) as color, i (i)}<i style:background={color}></i>{/each}
            </span>
          </dd>
        {:else}
          <dd>{shown(value)}</dd>
        {/if}
      {/each}
    </dl>
  </Dialog>
{/if}

<style>
  .apps {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-2) var(--space-4);
    overflow-y: auto;
    max-height: 50vh;
    margin: 0;
    font-size: var(--text-m);
  }

  dt {
    color: var(--muted);
  }

  dd {
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }

  .colors {
    display: flex;
    flex-wrap: wrap;
    margin-block-start: var(--space-1);
  }

  i {
    width: 16px;
    height: 16px;
  }
</style>
