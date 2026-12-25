<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getAttempt, getFiles, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { tasks, onClose }: { tasks: Task[]; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  /** 消せる worktree のあるタスク。プロジェクトを選ばずに始めたもののフォルダは、残す */
  let housed = $state.raw(untrack(() => tasks.flatMap(({ id, folder }) => (folder === null ? [] : id))));
  /** 保存していないファイルの数。分からなければ、出さない */
  const unsaved = untrack(() => Promise.all(tasks.map(({ id }) => getFiles().port.draftPaths(id)))).then((paths) => paths.flat().length, () => 0);
  /** worktree も消す */
  let both = $state(true);
  /** 失うものを、git の stash などに移してから消す。断られるまでは聞かない */
  let save = $state(false);
  let refused = $state(false);
  /** 誰が作ったものかを、調べ終えるまで */
  let looking = Promise.resolve();
  onMount(() => void (looking = look()));
  async function look(): Promise<void> {
    const made = await Promise.all(housed.map((id) => workspace.port.madeWorktree(id).catch(() => true)));
    housed = housed.filter((_, i) => made[i] !== null);
    // ほかの道具で作ったものは、選ばなければ残す
    both &&= !made.includes(false);
  }

  async function run(): Promise<string | null> {
    // すぐに押しても、選んでいないものを消さない
    await looking;
    const error = await attempt(async () => {
      // 途中で断られたら（worktree に変更が残っているなど）、そこで止める。消したものは、もう一覧に無い
      for (const { id } of tasks) if (workspace.board.tasks.some((task) => task.id === id)) await workspace.removeTask(id, !both, both && save);
    });
    refused = error !== null && both;
    return error;
  }
</script>

<Dialog title={t('task-remove-title', { count: tasks.length, task: tasks[0].title })} submit={t('task-remove-submit')} working={t('task-removing')} cancel={t('dialog-cancel')} danger {run} {onClose}>
  {t(housed.length && both ? 'task-remove-worktree-detail' : 'task-remove-detail')}
  {#await unsaved then count}{#if count}<b>{t('task-remove-unsaved', { count })}</b>{/if}{/await}
  {#if housed.length}<SwitchField label={t('task-remove-worktree')} bind:checked={both} />{/if}
  {#if refused && both}<SwitchField label={t('worktrees-save')} bind:checked={save} />{/if}
</Dialog>
