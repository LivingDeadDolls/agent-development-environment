import type { Board, Project, Task } from './workspace.ts';

export interface ProjectGroup {
  project: Project;
  tasks: Task[];
}

/** 大文字と小文字、全角と半角、macOS のフォルダ名で分かれている濁点（か + ゛）を、同じとみなす。 */
export const plain = (text: string) => text.normalize('NFKC').toLowerCase();

/** 名前が一致したプロジェクトはタスクを全部、ほかは一致したタスクだけを残す。何も残らないプロジェクトは出さない。 */
export function filterProjects({ projects, tasks }: Board, query: string): ProjectGroup[] {
  const word = plain(query.trim());
  const hit = (text: string) => plain(text).includes(word);
  return projects
    .map((project) => ({ project, tasks: tasks.filter((t) => t.project === project.id && (hit(project.name) || hit(t.title))) }))
    .filter((group) => hit(group.project.name) || group.tasks.length > 0);
}
