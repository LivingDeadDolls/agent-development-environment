<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getAttempt, getFiles, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  /** 消せる worktree がある。プロジェクトを選ばずに始めたもののフォルダは、残す */
  let housed = $state(untrack(() => task.folder !== null));
  /** 保存していないファイルの数。分からなければ、出さない */
  const unsaved = untrack(() => getFiles().port.draftPaths(task.id)).then((paths) => paths.length, () => 0);
  /** worktree も消す */
  let both = $state(true);
  /** 失うものを、git の stash などに移してから消す。断られるまでは聞かない */
  let save = $state(false);
  let refused = $state(false);
  /** 誰が作ったものかを、調べ終えるまで */
  let looking = Promise.resolve();
  onMount(() => void (looking = look()));
  async function look(): Promise<void> {
    const made = housed && (await workspace.port.madeWorktree(task.id).catch(() => true));
    housed &&= made !== null;
    // ほかの道具で作ったものは、選ばなければ残す
    both &&= made !== false;
  }

  async function run(): Promise<string | null> {
    // すぐに押しても、選んでいないものを消さない
    await looking;
    const error = await attempt(() => workspace.removeTask(task.id, !both, both && save));
    refused = error !== null && both;
    return error;
  }
</script>

<Dialog title={t('task-remove-title', { task: task.title })} submit={t('task-remove-submit')} working={t('task-removing')} cancel={t('dialog-cancel')} danger {run} {onClose}>
  {t(housed && both ? 'task-remove-worktree-detail' : 'task-remove-detail')}
  {#await unsaved then count}{#if count}<b>{t('task-remove-unsaved', { count })}</b>{/if}{/await}
  {#if housed}<SwitchField label={t('task-remove-worktree')} bind:checked={both} />{/if}
  {#if refused && both}<SwitchField label={t('worktrees-save')} bind:checked={save} />{/if}
</Dialog>
