<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getFiles, getFormat, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import PickList from '../../components/PickList.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { MessageCall } from '../../domain/messages.gen.ts';
  import type { Worktree } from '../../domain/workspace.ts';
  import { daysSince, inOrder, isDone, isRemovable } from '../../domain/worktrees.ts';

  /** 今ある worktree を並べ、いらないものを選んで消す。 */
  let { onClose }: { onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const attempt = getAttempt();
  const workspace = getWorkspace();

  /** 読み終えるまで null */
  let all = $state.raw<Worktree[] | null>(null);
  /** フォルダ → 大きさ（バイト）。分かったものから入る */
  let sizes = $state.raw<Record<string, number | null>>({});
  let chosen = $state.raw<string[]>([]);
  /** 失うものを、git の stash などに移してから消す */
  let save = $state(false);
  let closed = false;
  onMount(() => {
    void load();
    return () => (closed = true);
  });

  async function load() {
    try {
      all = inOrder(await workspace.port.worktrees());
    } catch (e) {
      workspace.error = toMessage(e);
      return onClose();
    }
    // 1 つずつ調べる（ディスクを読み続けて、ほかの作業を遅くしない）
    for (const { folder } of all) {
      if (closed) return;
      const size = await workspace.port.folderSize(folder).catch(() => null);
      sizes = { ...sizes, [folder]: size };
    }
  }

  const picked = $derived(all?.filter(({ folder }) => chosen.includes(folder)) ?? []);
  const risky = $derived(picked.some(({ problem }) => problem !== null));
  const { port } = getFiles();
  /** 選んだタスクの、保存していないファイルの数。分からなければ、出さない */
  const unsaved = $derived(Promise.all(picked.flatMap(({ task }) => (task === null ? [] : [port.draftPaths(task)]))).then((paths) => paths.flat().length, () => 0));
  const total = $derived(picked.reduce((sum, { folder }) => sum + (sizes[folder] ?? 0), 0));
  const done = $derived(all?.filter((one) => isDone(one, Date.now())).map(({ folder }) => folder) ?? []);
  const sizeOf = (bytes: number) => (bytes >= 1e9 ? t('size-gb', { value: (bytes / 1e9).toFixed(1) }) : t('size-mb', { value: Math.ceil(bytes / 1e6) }));
  const titleOf = ({ task, branch, folder }: Worktree) => workspace.board.tasks.find(({ id }) => id === task)?.title ?? branch ?? folder.split('/').at(-1)!;

  function stateOf({ busy, problem, merged }: Worktree): string {
    if (busy) return t('worktrees-busy');
    if (problem) return problem.key === ('error-worktree-changed' satisfies MessageCall[0]) ? t('worktrees-changed') : format(problem.key, problem.args);
    return merged ? t('worktrees-merged') : t('worktrees-ahead');
  }
  const detailOf = (one: Worktree) =>
    [workspace.board.projects.find(({ id }) => id === one.project)?.name, stateOf(one), t('worktrees-used', { days: daysSince(one.used, Date.now()) }), sizes[one.folder] && sizeOf(sizes[one.folder]!)].filter(Boolean).join(' · ');
  const picks = $derived(all?.map((one) => ({ value: one.folder, name: titleOf(one), detail: detailOf(one), disabled: !isRemovable(one) })) ?? []);

  /** 途中で断られたら、そこで止める。消したものは、一覧から外す。 */
  const run = () =>
    attempt(async () => {
      for (const one of picked) {
        const saving = one.problem !== null;
        if (one.task === null) await workspace.port.removeWorktree(one.project, one.folder, saving);
        else await workspace.removeTask(one.task, false, saving);
        all = all!.filter((other) => other !== one);
        chosen = chosen.filter((folder) => folder !== one.folder);
      }
    });
</script>

<Dialog title={t('worktrees-title')} submit={all?.length ? t('worktrees-remove') : undefined} working={t('task-removing')} cancel={t('dialog-close')} danger disabled={!picked.length || (risky && !save)} run={all?.length ? run : undefined} {onClose}>
  {#if !all}
    <p>{t('worktrees-loading')}</p>
  {:else if !all.length}
    <p>{t('worktrees-none')}</p>
  {:else}
    <div class="list"><PickList label={t('worktrees-title')} {picks} many bind:chosen /></div>
    {#if done.some((folder) => !chosen.includes(folder))}
      <div><Button size="small" label={t('worktrees-pick', { count: done.length })} onclick={() => (chosen = [...new Set([...chosen, ...done])])} /></div>
    {/if}
    {#if risky}<SwitchField label={t('worktrees-save')} bind:checked={save} />{/if}
    {#if picked.length}
      <p>{picked.some(({ task }) => task !== null) ? t('worktrees-chosen-tasks', { count: picked.length, size: sizeOf(total) }) : t('worktrees-chosen', { count: picked.length, size: sizeOf(total) })}</p>
      {#await unsaved then count}{#if count}<b>{t('task-remove-unsaved', { count })}</b>{/if}{/await}
    {/if}
  {/if}
</Dialog>

<style>
  .list {
    overflow-y: auto;
    max-height: 45vh;
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
