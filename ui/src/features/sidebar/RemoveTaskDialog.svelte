<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getFiles, getHost, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import CodeBlock from '../../components/CodeBlock.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Cleanup, Task } from '../../domain/workspace.ts';

  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const host = getHost();
  /** 保存していないファイルの数。分からなければ、出さない */
  const unsaved = untrack(() => getFiles().port.draftPaths(task.id)).then((paths) => paths.length, () => 0);
  /** worktree も消す */
  let both = $state(true);
  /** 消す前のコマンドがうまくいかず、止まった理由。content は、まだ許可していないファイルの中身 */
  let stopped = $state.raw<{ why: string; shown: string; content?: string } | null>(null);

  function reason(e: unknown): typeof stopped {
    const { key, args: { command = '', detail = '', file = '', content = '' } = {} } = toMessage(e);
    const shown = `$ ${command}\n${detail}`;
    if (key === 'error-cleanup-failed') return { why: t('task-stopped-failed'), shown };
    if (key === 'error-cleanup-late') return { why: t('task-stopped-late'), shown };
    // 目に見えない文字も、あることが分かるように
    if (key === 'error-cleanup-refused') return { why: t('task-stopped-refused', { file: String(file) }), shown: String(content).replace(/[^\P{C}\n\t]/gu, '\uFFFD'), content: String(content) };
    return null;
  }

  async function remove(cleanup: Cleanup): Promise<string | null> {
    let why: typeof stopped = null;
    const failed = await attempt(() =>
      workspace.removeTask(task.id, !both, cleanup).catch((e) => {
        why = reason(e);
        throw e;
      }),
    );
    if (!why) return failed;
    stopped = why;
    // 理由は、上に出す
    return '';
  }
  const allowed = $derived(stopped?.content);
</script>

<Dialog
  title={t(stopped ? 'task-stopped-title' : 'task-remove-title', { task: task.title })}
  submit={t(stopped ? 'task-stopped-submit' : 'task-remove-submit')}
  working={t('task-removing')}
  cancel={t('dialog-cancel')}
  danger
  first={allowed === undefined ? undefined : { label: t('task-stopped-allow'), run: () => remove({ allow: allowed }) }}
  run={() => remove(stopped ? 'skip' : 'run')}
  {onClose}
>
  {#snippet children(busy)}
    {#if stopped}
      <span role="alert">{stopped.why}</span>
      {const text = $derived(stopped.shown)}
      <CodeBlock {text} label={t('code-copy')} copied={t('code-copied')} oncopy={() => host.copy(text)} />
    {:else}
      {t(task.folder !== null && both ? 'task-remove-worktree-detail' : 'task-remove-detail')}
      {#await unsaved then count}{#if count}<b>{t('task-remove-unsaved', { count })}</b>{/if}{/await}
      {#if task.folder !== null}<SwitchField label={t('task-remove-worktree')} bind:checked={both} disabled={busy} />{/if}
    {/if}
  {/snippet}
</Dialog>
