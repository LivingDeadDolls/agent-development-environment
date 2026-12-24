import type { Message } from './translate.ts';

export interface Project {
  id: number;
  /** 利用者が決めた名前。決めていなければ、フォルダの名前 */
  name: string;
  path: string;
  folder_name: string;
  /** 利用者が選んだ、一覧に出す画像のパス。もう無いこともある */
  icon: string | null;
}

export interface Task {
  id: number;
  project: number;
  title: string;
  /** このタスクだけの作業フォルダ（worktree）。無ければ、プロジェクトのフォルダで作業する */
  folder: string | null;
  /** まだ使えないタスク（worktree を作っている途中など）の様子 */
  making: Making | null;
}

/** 新しいタスクで作業する所。項目の説明は crates/task/src/making.rs の Place */
export type Place = { kind: 'project' } | { kind: 'new'; branch: string; base: string } | { kind: 'existing'; branch: string };

/** 作業する所ができたら始めるもの */
export interface Launch {
  /** プラグインのコマンド（<プラグイン>.<コマンド>） */
  command: string;
  /** 最初の指示。空なら、渡さない */
  prompt: string;
}

/** タスクを使えるようにするまでに、残っていること */
export interface Plan {
  place: Place;
  launch: Launch | null;
}

export interface Making {
  plan: Plan;
  /** 今していること（起点を取りに行く、worktree を作る、決めてあるものを始める）。止まっていれば null */
  step: 'fetch' | 'create' | 'start' | null;
  /** 止まった理由。途中でアプリを終えたのなら、無い */
  error: Message | null;
}

/** worktree の起点に選べるブランチ */
export interface Branch {
  name: string;
  /** リモートのもの */
  remote: boolean;
  /** 使っている作業フォルダ。プロジェクトのフォルダのこともある */
  folder: string | null;
  /** そこで作業しているタスク */
  task: number | null;
}

/** 一覧の全部。プロジェクトは並べ替えた順、タスクは足した順。 */
export interface Board {
  projects: Project[];
  tasks: Task[];
  /** 最後に開いたタスク。起動したときにだけ見る */
  opened: number | null;
}

/** 1 つを選ぶ所に出す名前。同じ名前のものがあれば、場所の後ろを、見分けられる分だけ付ける（全部を付けると、途中で切れて同じに見える）。 */
export function projectLabel({ id, name, path }: Project, all: Project[]): string {
  const same = all.filter((other) => other.id !== id && other.name === name);
  if (!same.length) return name;
  const end = (path: string, count: number) => path.split('/').slice(-count).join('/');
  let count = 1;
  while (end(path, count) !== path && same.some((other) => end(other.path, count) === end(path, count))) count++;
  return `${name} (${end(path, count)})`;
}
