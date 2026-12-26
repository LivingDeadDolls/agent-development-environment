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
  /** 一覧の一番上に出しておく */
  pinned: boolean;
  /** 片付けた時刻（UNIX 秒）。一覧の下にたたむだけで、中のターミナルは動いたまま */
  archived: number | null;
  /** プロジェクトのフォルダそのもの。プロジェクトを選んだときに開く。一覧には並ばず、名前も無い */
  home: boolean;
  /** 紐付けたもの（Issue や PR など）の番号。プラグインが付ける。無ければ空 */
  label: string;
}

/** タスクの整理の変更。書いた項目だけを変える。 */
export interface TaskChange {
  pinned?: boolean;
  archived?: number | null;
  label?: string;
}

/** 新しいタスクで作業する所。項目の説明は crates/task/src/making.rs の Place */
export type Place = { kind: 'project' } | { kind: 'new'; branch: string; base: string; folder?: string } | { kind: 'existing'; branch: string; folder?: string };

/** 作業する所ができたら始めるもの */
export interface Launch {
  /** プラグインのコマンド（<プラグイン>.<コマンド>） */
  command: string;
  /** 最初の指示。空なら、渡さない */
  prompt: string;
  /** この起動だけの設定（プラグインの設定の名前 → 値） */
  settings?: Record<string, string>;
}

/** タスクを使えるようにするまでに、残っていること */
export interface Plan {
  place: Place;
  launch: Launch | null;
  /** 空けてある名前（place の branch と folder）を付けるプラグイン。無ければ、いつもの付け方にする */
  namer?: string;
}

export interface Making {
  plan: Plan;
  /** 今していること（名前を付ける、起点を取りに行く、worktree を作る、決めてあるものを始める）。止まっていれば null */
  step: 'name' | 'fetch' | 'create' | 'start' | null;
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

/** worktree を消す前のコマンドの扱い。allow は、リポジトリのファイルを、その中身なら許可して動かす */
export type Cleanup = 'run' | 'skip' | { allow: string };

/** 一覧の全部。プロジェクトもタスクも、並べ替えた順（後から足したものは、最後）。 */
export interface Board {
  projects: Project[];
  tasks: Task[];
  /** 最後に開いたタスク。起動したときにだけ見る */
  opened: number | null;
}

/** サイドバーの見せ方。次に起動したときのために覚える。形を知っているのは、画面だけ。 */
export interface View {
  hidden: boolean;
  /** 幅（px） */
  width: number;
  /** 段の名前 → たたんでいるか。無ければ、初めの形 */
  folds: Record<string, boolean>;
  /** スヌーズしたプロジェクトの番号 → 終わる時刻（UNIX 秒） */
  snoozed: Record<string, number>;
  /** 新しいタスクで、前に選んだエージェント（プラグインのコマンド）。空なら、使わない */
  starter: string;
}
export const FIRST_VIEW: View = { hidden: false, width: 260, folds: {}, snoozed: {}, starter: '' };

/** 1 つを選ぶ所に出す名前。同じ名前のものがあれば、場所の後ろを、見分けられる分だけ付ける（全部を付けると、途中で切れて同じに見える）。 */
export function projectLabel({ id, name, path }: Project, all: Project[]): string {
  const same = all.filter((other) => other.id !== id && other.name === name);
  if (!same.length) return name;
  const end = (path: string, count: number) => path.split('/').slice(-count).join('/');
  let count = 1;
  while (end(path, count) !== path && same.some((other) => end(other.path, count) === end(path, count))) count++;
  return `${name} (${end(path, count)})`;
}

// Map.groupBy は macOS 14.3 までの WebKit に無い
function groupBy<T>(items: T[], key: (item: T) => string): Map<string, T[]> {
  const groups = new Map<string, T[]>();
  for (const item of items) {
    const value = key(item);
    const group = groups.get(value);
    if (group) group.push(item);
    else groups.set(value, [item]);
  }
  return groups;
}

/** 一覧用の projectLabel。候補ごとに全件を探さず、同じ名前の中で、まだ見分けが付かないものだけ 1 階層ずつ伸ばす。 */
export function projectLabels(projects: Project[]): ReadonlyMap<number, string> {
  const labels = new Map<number, string>();
  for (const [name, same] of groupBy(projects, (project) => project.name)) {
    if (same.length === 1) {
      labels.set(same[0].id, name);
      continue;
    }
    let pending = same.map(({ id, path }) => ({ id, parts: path.split('/') }));
    for (let count = 1; pending.length; count++) {
      const ends = groupBy(pending, ({ parts }) => parts.slice(-count).join('/'));
      pending = [];
      for (const [end, matches] of ends) {
        for (const item of matches) {
          if (matches.length === 1 || count === item.parts.length) labels.set(item.id, `${name} (${end})`);
          else pending.push(item);
        }
      }
    }
  }
  return labels;
}
