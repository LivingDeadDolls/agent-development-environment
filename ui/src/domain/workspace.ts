export interface Project {
  id: number;
  name: string;
  path: string;
}

export interface Task {
  id: number;
  project: number;
  title: string;
}

/** 一覧の全部。どちらも足した順。 */
export interface Board {
  projects: Project[];
  tasks: Task[];
}
