import type { Project, Task } from '../../domain/workspace.ts';

/** 開くダイアログと、その相手。行が消えても閉じられるように、行ではなく Sidebar が持つ。 */
export type SidebarDialog = { kind: 'new-task'; project: Project; title?: string } | { kind: 'remove-project'; project: Project } | { kind: 'rename-task' | 'remove-task'; task: Task };
