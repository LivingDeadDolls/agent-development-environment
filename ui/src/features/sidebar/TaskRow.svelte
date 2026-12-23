<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import Menu from '../../components/Menu.svelte';
  import type { Task } from '../../domain/workspace.ts';
  import type { SidebarDialog } from './dialog.ts';

  let { task, onDialog }: { task: Task; onDialog: (dialog: SidebarDialog) => void } = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
</script>

<li>
  <button class="task" data-tooltip={task.title} aria-current={workspace.task === task.id} onclick={() => (workspace.task = task.id)}>{task.title}</button>
  <span class="more">
    <Menu
      label={t('task-menu', { task: task.title })}
      items={[
        { label: t('task-rename'), onclick: () => onDialog({ kind: 'rename-task', task }) },
        { label: t('task-remove'), onclick: () => onDialog({ kind: 'remove-task', task }) },
      ]}
    />
  </span>
</li>

<style>
  li {
    position: relative;
    padding-block-end: var(--space-1);
  }

  /* 行に乗せたときと、キーボードで来たときだけ見せる（メニューを開いている間も、フォーカスが中にある） */
  .more {
    opacity: 0;
  }

  li:hover .more,
  .more:focus-within {
    opacity: 1;
  }

  li .more {
    position: absolute;
    inset: 0 0 var(--space-1) auto;
    display: grid;
    align-items: center;
  }

  .task {
    display: block;
    overflow: hidden;
    width: 100%;
    /* 左は、プロジェクトの名前と同じ位置から（画像 20px とすき間 8px。枠線の 1px を引く） */
    padding: var(--space-2) 30px var(--space-2) 27px;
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
