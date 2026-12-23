<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Status } from '../../domain/layout.ts';
  import type { Task } from '../../domain/workspace.ts';
  import type { SidebarDialog } from './dialog.ts';

  let { task, status, onDialog }: { task: Task; status: Status | null; onDialog: (dialog: SidebarDialog) => void } = $props();
  const t = getTranslate();
  const workspace = getWorkspace();

  function pick() {
    // 検索欄で探して押したときも、続きはターミナルに打つ（TabArea は、打っている途中の入力欄を残す）
    (document.activeElement as HTMLElement | null)?.blur();
    workspace.pick(task.id);
  }
</script>

<li>
  <ContextMenu
    label={t('task-menu', { task: task.title })}
    items={[
      { label: t('task-rename'), onclick: () => onDialog({ kind: 'rename-task', task }) },
      { label: t('task-remove'), onclick: () => onDialog({ kind: 'remove-task', task }) },
    ]}
  >
    <button class="task" data-tooltip={task.title} aria-current={workspace.task === task.id} onclick={pick}>{#if status}<span class="status"><StatusMark {status} label={statusLabel(t, status)} /></span>{/if}{task.title}</button>
  </ContextMenu>
</li>

<style>
  li {
    padding-block-end: var(--space-1);
  }

  .task {
    position: relative;
    display: block;
    overflow: hidden;
    width: 100%;
    /* 左は、プロジェクトの名前と同じ位置から（画像 20px とすき間 8px。枠線の 1px を引く） */
    padding: var(--space-2) 10px var(--space-2) 27px;
    border: 1px solid transparent;
    border-radius: var(--radius-l);
    background: color-mix(in srgb, var(--raised) 35%, transparent);
    color: color-mix(in srgb, var(--fg) 80%, transparent);
    font-size: var(--text-l);
    line-height: 1.375;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition:
      background-color 150ms,
      color 150ms;
  }

  /* 名前の位置をずらさないように、左の余白に出す */
  .status {
    position: absolute;
    inset-block: 0;
    inset-inline-start: 7px;
    display: grid;
    align-items: center;
  }

  li:hover .task {
    background: color-mix(in srgb, var(--raised) 70%, transparent);
    color: var(--fg);
  }

  .task[aria-current='true'] {
    border-color: var(--line);
    background: var(--raised);
    color: var(--fg);
  }
</style>
