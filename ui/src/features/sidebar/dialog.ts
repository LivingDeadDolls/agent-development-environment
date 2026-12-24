import type { Port, Project, Task } from '../../domain/workspace.ts';

/** 開くダイアログと、その相手。行が消えても閉じられるように、行ではなく Sidebar が持つ。 */
export type SidebarDialog = { kind: 'new-task'; project: Project; title?: string } | { kind: 'remove-project'; project: Project } | { kind: 'remove-task' | 'snooze' | 'stop'; tasks: Task[] } | { kind: 'note'; task: Task } | { kind: 'group'; projects: Project[] } | { kind: 'stop-port'; port: Port };
