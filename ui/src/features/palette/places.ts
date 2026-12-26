import type { AppContext } from '../../app/context.ts';
import type { Source } from '../../app/sources.ts';
import { statusLabel } from '../../app/status-label.ts';
import type { IconName } from '../../components/icons.ts';
import { labelOf, statusByTask, statusesOf, tabName, URGENT, type Label, type Pane } from '../../domain/layout.ts';
import type { Translate } from '../../domain/translate.ts';
import { projectLabel } from '../../domain/workspace.ts';

/** 打つ前に出す数 */
const FIRST = 6;
const lastOf = (path: string) => path.split('/').at(-1);

/** タスク。最近開いた順。 */
export function tasks({ format, workspace, layouts }: AppContext): Source {
  const t = format as Translate;
  return {
    id: 'task',
    title: () => t('palette-tasks'),
    // 開いているタスクを除くので、開いてすぐ Enter を押すと、前のタスクに戻る
    first: (all) => all.filter(({ id }) => id !== `${workspace.task}`).slice(0, FIRST),
    async load() {
      // 印が出ないだけなので、失敗は知らせない（サイドバーと同じ）
      const statuses = statusByTask(statusesOf(await layouts.active().catch(() => [])));
      const { projects, tasks } = workspace.board;
      const byProject = new Map(projects.map((project) => [project.id, project]));
      const labels = new Map<number, string>();
      const last = new Map(workspace.recent.map((task, i) => [task, i]));
      const turn = (task: number) => last.get(task) ?? last.size;
      return tasks
        .filter(({ home }) => !home)
        .toSorted((a, b) => turn(a.id) - turn(b.id))
        .map((task) => {
          const project = byProject.get(task.project)!;
          if (!labels.has(project.id)) labels.set(project.id, projectLabel(project, projects));
          const status = statuses.get(task.id) ?? null;
          return {
            id: `${task.id}`,
            label: task.title,
            detail: labels.get(project.id),
            // worktree のフォルダの名前は、ブランチの名前から付けてある
            words: task.folder === null ? undefined : lastOf(task.folder),
            icon: { project: project.name, image: workspace.images[project.id] ?? null },
            status: status && { status, label: statusLabel(t, status) },
            run() {
              workspace.toTerminal();
              workspace.task = task.id;
            },
          };
        });
    },
  };
}

/** プロジェクト。 */
export function projects({ format, workspace }: AppContext): Source {
  const t = format as Translate;
  return {
    id: 'project',
    title: () => t('palette-projects'),
    load: () =>
      workspace.board.projects.map(({ id, name, path }) => ({
        id: `${id}`,
        label: name,
        detail: path,
        icon: { project: name, image: workspace.images[id] ?? null },
        run() {
          workspace.toTerminal();
          workspace.project = id;
        },
      })),
  };
}

/** 開いているタブ。kindOf は、ペインの中身の種類から、アイコンと名前を引くもの（App.svelte）。 */
export function tabs({ format, workspace, layouts, plugins, host }: AppContext, kindOf: (pane: Pane, task: number) => { icon: IconName | { image: string }; title: (label: Label) => string }): Source {
  const t = format as Translate;
  return {
    id: 'tab',
    title: () => t('palette-tabs'),
    // 答えを待っているもの、終わったものなど
    first: (all) => URGENT.flatMap((status) => all.filter((tab) => tab.status?.status === status)).slice(0, FIRST),
    async load() {
      const { projects, tasks } = workspace.board;
      const all = await layouts.tabs();
      const label = ({ task, pane, front }: (typeof all)[number]) => ({ number: pane.number, command: front.command, title: tabName(pane.title, front, workspace.labelOf(task), plugins.agentName(front.command)) });
      // Map.groupBy は、macOS 14.3 までの WebKit に無い
      const own = new Map<number, typeof all>();
      for (const tab of all) own.set(tab.task, [...(own.get(tab.task) ?? []), tab]);
      return all
        // 何も動いていないターミナルは、どのタスクにもあり、見分けが付かない
        .filter(({ task, pane, front }) => task === workspace.task || pane.kind !== 'terminal' || front.command !== null)
        .map((tab) => {
          const { task: id, pane, front } = tab;
          const task = tasks.find((task) => task.id === id);
          const project = projects.find(({ id }) => id === task?.project);
          const image = plugins.iconOf(front.command);
          const { icon, title } = kindOf(pane, id);
          return {
            id: `${id}.${pane.id}`,
            label: title(labelOf(label(tab), own.get(id)!.map(label))),
            detail: t('running-place', { project: project?.name ?? '', task: task?.home ? t('task-home') : (task?.title ?? '') }),
            words: [front.command, front.label, front.title].filter(Boolean).join(' '),
            icon: image ? { image } : icon,
            status: front.status && { status: front.status, label: statusLabel(t, front.status) },
            run() {
              workspace.toTerminal();
              return host.showTab(`${id}.${pane.id}`);
            },
          };
        });
    },
  };
}
