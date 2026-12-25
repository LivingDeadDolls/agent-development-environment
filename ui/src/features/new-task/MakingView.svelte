<script lang="ts">
  import { getFormat, getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Making } from '../../domain/workspace.ts';

  /** まだ使えないタスクの、タブの代わり。進み具合か、止まった理由を出す。 */
  let { task, making }: { task: number; making: Making } = $props();
  const t = getTranslate();
  const format = getFormat();
  const workspace = getWorkspace();
  const plugins = getPlugins();
  const { title, folder } = $derived(workspace.board.tasks.find(({ id }) => id === task)!);
  const { plan, step, error } = $derived(making);
  /** worktree は、まだ無い */
  const homeless = $derived(plan.place.kind !== 'project');
  const agent = $derived(plugins.launchers.find(({ command }) => command === plan.launch?.command)?.title ?? plan.launch?.command ?? '');
  // 作り終えた worktree は、残っていることには無い
  const steps = $derived([
    ...(homeless || folder !== null ? ([['fetch', t('task-step-fetch')], ['create', t('task-step-create')]] as const) : []),
    ...(plan.launch ? ([['start', t('task-step-start', { agent })]] as const) : []),
  ]);
  const now = $derived(steps.findIndex(([name]) => name === step));

  /** やめさせて片付くまで、少し待つことがある */
  let removing = $state(false);
  async function remove() {
    removing = true;
    // 直して作り直せるように、書いたものを、新しいタスクの画面に戻す
    const written = { title, prompt: plan.launch?.prompt ?? '' };
    try {
      // 前からあった worktree（ほかの道具で作ったものなど）は残す
      const theirs = folder !== null && !(await workspace.port.madeWorktree(task).catch(() => false));
      await workspace.removeTask(task, theirs);
      if (!workspace.draft.title && !workspace.draft.prompt) workspace.draft = written;
    } catch (e) {
      workspace.error = toMessage(e);
    }
    removing = false;
  }
</script>

<div class="title-row" data-tauri-drag-region></div>
<div class="view">
  <section aria-live="polite">
    {#if step}
      <h2>{t('task-making', { task: title })}</h2>
      <ol>
        {#each steps as [name, label], i (name)}
          <li class={{ waiting: i > now }} aria-current={i === now ? 'step' : undefined}>
            <span>{#if i < now}<Icon name="check" size={13} />{:else if i === now}<StatusMark status="working" label={t('tab-working')} />{/if}</span>{label}
          </li>
        {/each}
      </ol>
      {#if homeless}
        <Button label={t('dialog-cancel')} disabled={removing} onclick={remove} />
      {:else}
        <!-- 始めるものが戻ってこなくても、使えるように -->
        <Button label={t('task-skip-start')} onclick={() => void workspace.resumeTask(task, true)} />
      {/if}
    {:else}
      <h2>{t('task-making-stopped', { task: title })}</h2>
      <p>{error ? format(error.key, error.args) : t('task-making-interrupted')}</p>
      <div class="buttons">
        <Button label={t('task-remove-submit')} disabled={removing} onclick={remove} />
        <Button label={homeless ? t('task-skip-worktree') : t('task-skip-start')} disabled={removing} onclick={() => void workspace.resumeTask(task, true)} />
        <Button label={t('task-retry')} primary disabled={removing} onclick={() => void workspace.resumeTask(task, false)} />
      </div>
    {/if}
  </section>
</div>

<style>
  .title-row {
    background: var(--bg-veil);
  }

  .view {
    display: grid;
    flex: 1;
    place-items: center;
    overflow-y: auto;
    padding: var(--space-5);
    background: var(--panel-veil);
  }

  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    align-items: center;
    max-width: 480px;
  }

  h2,
  ol,
  p {
    margin: 0;
  }

  h2 {
    font-size: var(--text-l);
    font-weight: 600;
    text-align: center;
    overflow-wrap: anywhere;
  }

  ol {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: 0;
    font-size: var(--text-m);
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  li span {
    display: grid;
    place-items: center;
    width: 13px;
    height: 13px;
    color: var(--done);
  }

  .waiting {
    color: var(--muted);
  }

  p {
    color: var(--err);
    font-size: var(--text-m);
    line-height: 1.5;
    text-align: center;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    justify-content: center;
  }
</style>
