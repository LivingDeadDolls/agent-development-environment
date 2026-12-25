import { statesOf, stateLabel } from '../../app/state-label.ts';
import type { MenuItem } from '../../components/MenuList.svelte';
import { snoozeTimes } from '../../domain/snooze.ts';
import type { Translate } from '../../domain/translate.ts';
import type { Task, TaskChange } from '../../domain/workspace.ts';
import type { SidebarDialog } from './dialog.ts';

/** メニューから頼めること。Sidebar が作る。 */
export interface TaskOps {
  pin: (tasks: Task[], on: boolean) => void;
  archive: (tasks: Task[]) => void;
  restore: (tasks: Task[]) => void;
  /** until は、終わる時刻（UNIX 秒）。0 なら、確認待ちになるまで */
  snooze: (tasks: Task[], until: number) => void;
  state: (tasks: Task[], state: string) => void;
  /** 元に戻すまでもない変更（未読・通知） */
  set: (tasks: Task[], change: TaskChange) => void;
  /** null なら、親から出す */
  nest: (tasks: Task[], parent: number | null) => void;
  /** 下のタスクも、一緒に選ぶ */
  choose: (task: Task) => void;
  rename: (task: Task) => void;
  /** 詳しい中身を出し、キーボードを移す */
  look: (task: Task) => void;
  copy: (text: string) => void;
  /** 選ばずに始めたタスクのフォルダを、プロジェクトにする */
  promote: (task: Task) => void;
  ask: (dialog: SidebarDialog) => void;
}

/** タスクの右クリックのメニュー。tasks は、選んだ全部。isNew は、未読か、まだ見ていない結果があるか。states は、設定で決めた状態の名前。isLoose は、プロジェクトを選ばずに始めたものか。own は、プラグインが足すもの。 */
export function taskMenu(t: Translate, tasks: Task[], { all: board, isNew, states, folderOf, isLoose, own }: { all: Task[]; isNew: (task: Task) => boolean; states: string[]; folderOf: (task: Task) => string; isLoose: (task: Task) => boolean; own: (task: Task) => MenuItem[] }, ops: TaskOps): MenuItem[] {
  if (!tasks.length) return [];
  const all = (test: (task: Task) => boolean) => tasks.every(test);
  const badge = tasks.length > 1 ? String(tasks.length) : null;
  const [task] = tasks;
  const listed = all(({ archived, snoozed }) => archived === null && snoozed === null);
  const archived = all((one) => one.archived !== null);
  const state = all((one) => one.state === task.state) ? task.state : null;
  const snooze: MenuItem[] = [
    ...snoozeTimes(new Date()).map(({ key, at }) => ({ label: t(key), onclick: () => ops.snooze(tasks, at) })),
    { label: t('task-snooze-pick'), lined: true, onclick: () => ops.ask({ kind: 'snooze', tasks }) },
    { label: t('task-snooze-open'), onclick: () => ops.snooze(tasks, 0) },
  ];
  const pinned = all((one) => one.pinned);
  const unread = all(isNew);
  const muted = all((one) => one.muted);
  /** 親にできるもの。同じプロジェクトの、自分の下にないもの */
  const under = (one: Task | undefined): boolean => !!one && (tasks.some(({ id }) => id === one.id) || under(board.find(({ id }) => id === one.parent)));
  const parents = all((one) => one.project === task.project) ? board.filter((one) => one.project === task.project && one.archived === null && !under(one)) : [];
  const children = tasks.length === 1 && board.some(({ parent }) => parent === task.id);
  return [
    ...(listed
      ? [
          { label: pinned ? t('task-unpin') : t('task-pin'), icon: 'pin', badge, onclick: () => ops.pin(tasks, !pinned) } satisfies MenuItem,
          { label: t('task-archive'), icon: 'archive', badge, onclick: () => ops.archive(tasks) } satisfies MenuItem,
        ]
      : [
          { label: archived ? t('task-restore') : t('task-wake'), icon: 'undo', badge, onclick: () => ops.restore(tasks) } satisfies MenuItem,
          ...(archived ? [] : [{ label: t('task-archive'), icon: 'archive', badge, onclick: () => ops.archive(tasks) } satisfies MenuItem]),
        ]),
    ...(archived ? [] : [{ label: t('task-snooze'), icon: 'clock', submenu: snooze } satisfies MenuItem]),
    { label: t('task-state'), icon: 'circle-check', submenu: [...statesOf(states), ''].map((name, i) => ({ label: name ? stateLabel(t, name) : t('task-state-none'), selected: name === state, lined: !name && i > 0, onclick: () => ops.state(tasks, name) })) },
    ...(parents.length || task.parent !== null
      ? [
          {
            label: t('task-parent'),
            icon: 'chevron-right',
            submenu: [{ label: t('task-parent-none'), selected: all((one) => one.parent === null), onclick: () => ops.nest(tasks, null) }, ...parents.map(({ id, title }, i) => ({ label: title, lined: !i, selected: all((one) => one.parent === id), onclick: () => ops.nest(tasks, id) }))],
          } satisfies MenuItem,
        ]
      : []),
    ...(children ? [{ label: t('task-choose-children'), icon: 'check', onclick: () => ops.choose(task) } satisfies MenuItem] : []),
    { label: unread ? t('task-read') : t('task-unread'), icon: 'dot', badge, lined: true, onclick: () => ops.set(tasks, { unread: !unread }) },
    { label: muted ? t('task-unmute') : t('task-mute'), icon: muted ? 'bell' : 'bell-off', badge, onclick: () => ops.set(tasks, { muted: !muted }) },
    ...(tasks.length > 1
      ? []
      : ([
          { label: t('task-look'), icon: 'eye', lined: true, onclick: () => ops.look(task) },
          { label: t('task-rename'), icon: 'pencil', onclick: () => ops.rename(task) },
          { label: t('task-note'), icon: 'note', onclick: () => ops.ask({ kind: 'note', task }) },
          ...(task.folder === null && task.making === null ? [{ label: t('task-move-out'), icon: 'branch' as const, onclick: () => ops.ask({ kind: 'move-out', task }) }] : []),
          ...(isLoose(task) ? [{ label: t('task-promote'), icon: 'folder-plus' as const, onclick: () => ops.promote(task) }] : []),
          {
            label: t('task-copy'),
            icon: 'copy',
            submenu: [
              { label: t('task-copy-path'), onclick: () => ops.copy(folderOf(task)) },
              { label: t('task-copy-name'), onclick: () => ops.copy(task.title) },
              { label: t('task-copy-number'), onclick: () => ops.copy(String(task.id)) },
            ],
          },
          ...(archived ? [] : own(task)).map((item, i) => ({ ...item, lined: i === 0 })),
        ] satisfies MenuItem[])),
    { label: t('task-stop'), icon: 'power', badge, lined: true, onclick: () => ops.ask({ kind: 'stop', tasks }) },
    { label: t('task-remove'), icon: 'trash', badge, onclick: () => ops.ask({ kind: 'remove-task', tasks }) },
  ];
}
