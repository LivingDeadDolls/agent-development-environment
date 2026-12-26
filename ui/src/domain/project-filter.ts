import type { Board, Project, Task } from './workspace.ts';

export interface ProjectGroup {
  project: Project;
  tasks: Task[];
}

/** 大文字と小文字、全角と半角、macOS のフォルダ名で分かれている濁点（か + ゛）を、同じとみなす。 */
export const plain = (text: string) => text.normalize('NFKC').toLowerCase();

/** 名前が一致したプロジェクトはタスクが無くても残し、あれば全部を出す。ほかは一致したタスクだけを出す。 */
export function filterProjects({ projects, tasks }: Board, query: string): ProjectGroup[] {
  const word = plain(query.trim());
  const hit = (text: string) => plain(text).includes(word);
  const groups = new Map<number, ProjectGroup & { showAll: boolean }>();
  for (const project of projects) {
    groups.set(project.id, { project, tasks: [], showAll: !word || hit(project.name) });
  }
  for (const task of tasks) {
    const group = groups.get(task.project);
    if (group && (group.showAll || hit(task.title))) group.tasks.push(task);
  }
  const result: ProjectGroup[] = [];
  for (const { project, tasks, showAll } of groups.values()) {
    if (showAll || tasks.length) result.push({ project, tasks });
  }
  return result;
}
