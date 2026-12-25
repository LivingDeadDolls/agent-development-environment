<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getHost, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import type { SkillState } from '../../ports/host.ts';
  import Row from './Row.svelte';

  /** エージェントに CLI の使い方を教えるスキルの、インストールと更新。 */
  const t = getTranslate();
  const host = getHost();
  const attempt = getAttempt();
  /** 調べ終わるまで undefined、置いていなければ null */
  let placed = $state<SkillState | null>();
  let error = $state<string | null>(null);
  let busy = $state(false);

  const look = () => attempt(async () => void (placed = await host.skillState()));
  onMount(async () => void (error = await look()));
  async function install() {
    busy = true;
    error = (await attempt(() => host.installSkill())) ?? (await look());
    busy = false;
  }
</script>

<Row label={t('settings-skill')} detail={t('settings-skill-detail')}>
  {#if placed === null}<Button label={t('settings-skill-install')} size="small" disabled={busy} onclick={() => void install()} />
  {:else if placed === 'old'}<Button label={t('settings-skill-update')} size="small" disabled={busy} onclick={() => void install()} />
  {:else if placed}<span>{placed === 'edited' ? t('settings-skill-edited') : t('settings-skill-current')}</span>{/if}
</Row>
{#if error}<p role="alert">{error}</p>{/if}

<style>
  span {
    color: var(--muted);
    font-size: var(--text-m);
  }

  p {
    margin: 0;
    padding: var(--space-3) var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
