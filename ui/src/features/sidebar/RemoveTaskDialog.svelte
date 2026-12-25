<script lang="ts">
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  /** worktree も消す */
  let both = $state(true);
  /** 消す前のコマンドがうまくいかず、止まった理由。もう一度押すと、そのコマンドを動かさずに消す */
  let stopped = $state.raw<{ why: string; output: string } | null>(null);

  function reason(e: unknown): typeof stopped {
    const { key, args: { command = '', detail = '', file = '' } = {} } = toMessage(e);
    const output = `$ ${command}\n${detail}`;
    if (key === 'error-cleanup-failed') return { why: t('task-stopped-failed'), output };
    if (key === 'error-cleanup-late') return { why: t('task-stopped-late'), output };
    if (key === 'error-cleanup-refused') return { why: t('task-stopped-refused', { file: String(file) }), output: '' };
    return null;
  }

  async function remove(): Promise<string | null> {
    let why: typeof stopped = null;
    const failed = await attempt(() =>
      workspace.removeTask(task.id, !both, !!stopped).catch((e) => {
        why = reason(e);
        throw e;
      }),
    );
    if (!why) return failed;
    stopped = why;
    // 理由は、下に書く
    return '';
  }
</script>

<Dialog
  title={t(stopped ? 'task-stopped-title' : 'task-remove-title', { task: task.title })}
  submit={t(stopped ? 'task-stopped-submit' : 'task-remove-submit')}
  working={t('task-removing')}
  cancel={t('dialog-cancel')}
  danger
  run={remove}
  {onClose}
>
  {#if stopped}
    <span role="alert">{stopped.why}</span>
    {#if stopped.output}<pre>{stopped.output}</pre>{/if}
  {:else}
    {t(task.folder !== null && both ? 'task-remove-worktree-detail' : 'task-remove-detail')}
    {#if task.folder !== null}<SwitchField label={t('task-remove-worktree')} bind:checked={both} />{/if}
  {/if}
</Dialog>

<style>
  pre {
    overflow: auto;
    max-height: 200px;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-m);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
