<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getAttempt, getChanges, getFormat, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import type { ChangedFile } from '../../domain/changes.ts';
  import BranchBar from './BranchBar.svelte';
  import ChangeList from './ChangeList.svelte';
  import CommitBox from './CommitBox.svelte';
  import DiscardDialog from './DiscardDialog.svelte';
  import DoingBand from './DoingBand.svelte';

  /** タスクの作業フォルダのソース管理。タスクごとに作り直す。 */
  let { task, focused }: { task: number; focused: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const attempt = getAttempt();
  const settings = getSettings();
  const store = getChanges();
  const changes = untrack(() => store.of(task));
  const { now } = $derived(changes);
  const conflicts = $derived(now?.files.filter(({ area }) => area === 'conflicted').length ?? 0);
  /** 絞り込む欄。出していなければ null */
  let typed = $state<string | null>(null);
  let discarding = $state.raw<ChangedFile[] | null>(null);
  let error = $state<string | null>(null);

  onMount(() => changes.follow());

  async function start() {
    error = await attempt(() => changes.port.start(task));
    await changes.load();
  }
</script>

{#if changes.inside.all.length > 1}
  <div class="filter"><SelectField label={t('change-repository')} bind:value={() => changes.inside.chosen, (path) => void changes.choose(path)} options={changes.inside.all.map((path) => ({ value: path, label: path }))} /></div>
{/if}
{#if changes.error}
  <p role="alert">{format(changes.error.key, changes.error.args)}</p>
{:else if now === null}
  <div class="none">
    <p>{t('change-unmanaged')}</p>
    <Button label={t('change-start')} onclick={start} />
    {#if error}<p role="alert">{error}</p>{/if}
  </div>
{:else if now}
  <BranchBar {changes} {now} filtering={typed !== null} onFilter={() => (typed = typed === null ? '' : null)} onDiscardAll={() => (discarding = now.files.filter(({ area }) => area === 'unstaged' || area === 'untracked'))} />
  {#if now.doing}<DoingBand {changes} doing={now.doing} {conflicts} />{/if}
  <CommitBox {changes} {now} />
  {#if typed !== null}
    <!-- svelte-ignore a11y_autofocus -->
    <div class="filter"><SearchField label={t('change-filter')} bind:value={typed} autofocus onkeydown={(event) => event.key === 'Escape' && (typed = null)} /></div>
  {/if}
  <ChangeList {changes} {now} tree={settings.config.changes.tree} typed={typed ?? ''} {focused} onDiscard={(files) => (discarding = files)} />
{/if}
{#if discarding}<DiscardDialog {changes} files={discarding} onClose={() => (discarding = null)} />{/if}

<style>
  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    text-align: center;
  }

  .none {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }

  .none p {
    flex: none;
  }

  .filter {
    display: flex;
    flex: none;
    padding: 0 var(--space-2) var(--space-2);
  }
</style>
