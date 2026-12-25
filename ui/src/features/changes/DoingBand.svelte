<script lang="ts">
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import type { ChangedFile, Doing } from '../../domain/changes.ts';
  import AskButton from './AskButton.svelte';

  /** マージやリベースの途中で止まっていることと、続けるか、やめるか。 */
  let { changes, doing, conflicts }: { changes: TaskChanges; doing: Doing; conflicts: ChangedFile[] } = $props();
  const t = getTranslate();
  const names = $derived({ merge: t('change-doing-merge'), rebase: t('change-doing-rebase'), 'cherry-pick': t('change-doing-pick'), revert: t('change-doing-revert'), bisect: t('change-doing-bisect') });
  const { operation, step } = $derived(doing);
  let giving = $state(false);
  async function abort() {
    void changes.act({ do: 'step', step: 'abort' });
    return null;
  }
</script>

<div class="band" role="status">
  <strong>{names[operation]}{#if step}<small>{t('change-doing-step', { now: step[0], all: step[1] })}</small>{/if}</strong>
  {#if conflicts.length}<span>{t('change-doing-conflicts', { count: conflicts.length })}</span>{/if}
  <div>
    <Button label={t('change-abort')} size="small" disabled={!!changes.busy} onclick={() => (giving = true)} />
    {#if operation === 'rebase' || operation === 'cherry-pick'}<Button label={t('change-skip')} size="small" disabled={!!changes.busy} onclick={() => void changes.act({ do: 'step', step: 'skip' })} />{/if}
    {#if operation !== 'bisect'}<Button label={t('change-continue')} size="small" primary={!conflicts.length} disabled={!!changes.busy || conflicts.length > 0} onclick={() => void changes.act({ do: 'step', step: 'continue' })} />{/if}
    {#if conflicts.length}<AskButton task={changes.task} label={t('change-resolve-ask')} text={() => t('change-resolve-request', { what: names[operation], files: conflicts.map(({ path }) => `- ${path}`).join('\n') })} />{/if}
  </div>
</div>
{#if giving}
  <Dialog title={t('change-abort-title')} submit={t('change-abort-submit')} cancel={t('dialog-cancel')} danger run={abort} onClose={() => (giving = false)}>
    <p>{t('change-abort-detail')}</p>
    {#if step && step[0] > 1}<p>{t('change-abort-steps')}</p>{/if}
  </Dialog>
{/if}

<style>
  .band {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 6px;
    margin: 0 var(--space-2) var(--space-2);
    padding: var(--space-2);
    border: 1px solid var(--warn);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
  }

  strong {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    color: var(--warn);
    font-weight: 600;
  }

  small,
  span {
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: normal;
  }

  div > div {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
