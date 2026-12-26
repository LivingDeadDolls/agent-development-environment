import type { AppContext } from '../../app/context.ts';
import type { Source } from '../../app/sources.ts';
import { statusLabel } from '../../app/status-label.ts';
import type { IconName } from '../../components/icons.ts';
import { nameOf, statusByTask, statusesOf, tabName, URGENT, type Label, type Pane } from '../../domain/layout.ts';
import type { Translate } from '../../domain/translate.ts';
import { projectLabel, projectLabels } from '../../domain/workspace.ts';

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
      if (!tasks.length) return [];
      const byProject = new Map(projects.map((project) => [project.id, project]));
      // 1 件だけなら、ほかのプロジェクトの表示名は要らない
      const labels = tasks.length === 1 ? null : projectLabels(projects);
      const last = new Map(workspace.recent.map((task, i) => [task, i]));
      const turn = (task: number) => last.get(task) ?? last.size;
      return tasks
        .filter(({ home }) => !home)
        .toSorted((a, b) => turn(a.id) - turn(b.id))
        .map((task) => {
          const project = byProject.get(task.project)!;
          const status = statuses.get(task.id) ?? null;
          return {
            id: `${task.id}`,
            label: task.title,
            detail: labels ? labels.get(project.id) : projectLabel(project, projects),
            // worktree のフォルダの名前は、ブランチの名前から付けてある
            words: task.folder === null ? undefined : lastOf(task.folder),
            icon: { project: project.name, image: workspace.images[project.id] ?? null },
            status: status && { status, label: statusLabel(t, status) },
            run() {
              workspace.show(task.id);
              if (workspace.task === task.id) workspace.toTerminal();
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
          // パレットを開いた後で、ほかから消されたかもしれない
          if (!workspace.board.projects.some((project) => project.id === id)) return;
          workspace.toTerminal();
          workspace.project = id;
        },
      })),
  };
}

/** 開いているタブ。kindOf は、ペインの中身の種類から、アイコンと名前を引くもの（App.svelte）。 */
export function tabs({ format, workspace, layouts, plugins, host }: AppContext, kindOf: (pane: Pane, task: number) => { icon: IconName | { image: string } | { file: string }; title: (label: Label) => string }): Source {
  const t = format as Translate;
  return {
    id: 'tab',
    title: () => t('palette-tabs'),
    // 答えを待っているもの、終わったものなど
    first: (all) => URGENT.flatMap((status) => all.filter((tab) => tab.status?.status === status)).slice(0, FIRST),
    async load() {
      const { projects, tasks } = workspace.board;
      const all = await layouts.tabs();
      const byTask = new Map<number, (typeof tasks)[number]>();
      for (const task of tasks) byTask.set(task.id, task);
      const byProject = new Map(projects.map((project) => [project.id, project]));

      // labelOf と同じく、候補に出さないペインも含めて、同じタスクの同名のものに番号を付ける。
      const labeled = all.map(({ task, pane, front }) => ({ task, pane, front, label: { number: pane.number, command: front.command, title: tabName(pane.title, front, workspace.labelOf(task), plugins.agentName(front.command)) } }));
      const byName = new Map<string, typeof labeled>();
      for (const tab of labeled) {
        const name = nameOf(tab.label);
        if (!name) continue;
        const key = `${tab.task}:${name}`;
        const group = byName.get(key);
        if (group) group.push(tab);
        else byName.set(key, [tab]);
      }
      for (const group of byName.values()) {
        group.sort((a, b) => a.pane.number - b.pane.number);
        group.forEach(({ pane, label }, i) => {
          // 種類が違うと元の番号が同じことがある。数えるのは、番号が小さいものだけ。
          const previous = group[i - 1];
          label.number = previous?.pane.number === pane.number ? previous.label.number : i + 1;
        });
      }
      return labeled
        // 何も動いていないターミナルは、どのタスクにもあり、見分けが付かない
        .filter(({ task, pane, front }) => task === workspace.task || pane.kind !== 'terminal' || front.command !== null)
        .map(({ task: id, pane, front, label }) => {
          const task = byTask.get(id);
          const project = task && byProject.get(task.project);
          const image = plugins.iconOf(front.command);
          const { icon, title } = kindOf(pane, id);
          return {
            id: `${id}.${pane.id}`,
            label: title(label),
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
