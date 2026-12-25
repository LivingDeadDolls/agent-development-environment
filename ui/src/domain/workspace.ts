import type { Message } from './translate.ts';

export interface Project {
  id: number;
  /** 利用者が決めた名前。決めていなければ、フォルダの名前 */
  name: string;
  path: string;
  folder_name: string;
  /** 利用者が選んだ、一覧に出す画像のパス。もう無いこともある */
  icon: string | null;
  /** まとめて出すグループの名前。入れていなければ空 */
  group: string;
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
  /** この時刻（UNIX 秒）まで、一覧の下にたたんでおく。0 なら、確認待ちになるまで */
  snoozed: number | null;
  /** 後で見るための印。開くと消える */
  unread: boolean;
  /** 中のプログラムのことを知らせない */
  muted: boolean;
  /** 状態の名前。付けていなければ空 */
  state: string;
  /** 利用者やエージェントが書いたメモ */
  note: string;
  /** 最後に、続きを頼まれたか、中のプログラムの状態が変わった時刻（UNIX 秒） */
  active: number;
  /** このタスクから分けたもの。一覧では、その下に入れ子で出す。いつも同じプロジェクトのもの */
  parent: number | null;
  /** CLI から足した（エージェントが分けた仕事など） */
  by_cli: boolean;
  /** 名前を決めていないので、中のプログラムが付けた題に合わせる */
  auto: boolean;
}

/** 中で動いているものが待ち受けているポート */
export interface Port {
  task: number;
  /** 開いたペイン */
  pane: number;
  pid: number;
  port: number;
  program: string;
}

/** タスクの整理の変更。書いた項目だけを変える。 */
export interface TaskChange {
  pinned?: boolean;
  archived?: number | null;
  snoozed?: number | null;
  unread?: boolean;
  muted?: boolean;
  state?: string;
  note?: string;
  parent?: number | null;
}

/** 新しいタスクで作業する所。項目の説明は crates/task/src/making.rs の Place */
export type Place = { kind: 'project' } | { kind: 'new'; branch: string; base: string; only?: string[] } | { kind: 'existing'; branch: string; only?: string[] };

/** 作業する所ができたら始めるもの */
export interface Launch {
  /** プラグインのコマンド（<プラグイン>.<コマンド>） */
  command: string;
  /** 最初の指示。空なら、渡さない */
  prompt: string;
  /** この 1 回だけ変える、始めるものの設定（項目 → 値） */
  with: Record<string, string>;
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

/** 今ある worktree。項目の説明は crates/app-core/src/worktrees.rs の Worktree */
export interface Worktree {
  project: number;
  folder: string;
  branch: string | null;
  task: number | null;
  made: boolean;
  merged: boolean;
  /** UNIX 秒 */
  used: number;
  busy: boolean;
  problem: Message | null;
  saveable: boolean;
  /** 設定で決めた日数がたてば、自動で消す */
  idle: boolean;
}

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
  /** まとめ方 */
  group: 'project' | 'state' | 'none';
  /** タスクの並べ方。attention は、確認の要るものから */
  sort: 'manual' | 'name' | 'recent' | 'attention';
  projectSort: 'manual' | 'recent';
  /** 一覧に出さないプロジェクト */
  hiddenProjects: number[];
  /** かけている絞り込み */
  filters: Filter[];
  /** カードに出すもの */
  items: CardItem[];
  /** 名前だけの、詰めた形 */
  compact: boolean;
  /** 新しいタスクで、前に選んだエージェント（プラグインのコマンド）。空なら、使わない */
  starter: string;
}
/** 出すものを絞る条件。attention は未読・確認待ち・エラー、running は何かが動いているもの、worktree は専用の worktree のあるもの、mine は CLI で足したのではないもの */
export type Filter = 'attention' | 'running' | 'worktree' | 'mine';
export type CardItem = 'state' | 'note' | 'agents' | 'plugins' | 'branch' | 'ports' | 'time';
export const FIRST_VIEW: View = { hidden: false, width: 260, folds: {}, group: 'project', sort: 'manual', projectSort: 'manual', hiddenProjects: [], filters: [], items: ['state', 'note', 'agents', 'plugins'], compact: false, starter: '' };

/** かけている絞り込みの数。プロジェクトを隠しているのは、まとめて 1 つ */
export const filterCount = ({ filters, hiddenProjects }: View, projects: Project[]): number => filters.length + Number(projects.some(({ id }) => hiddenProjects.includes(id)));

/** 1 つを選ぶ所に出す名前。同じ名前のものがあれば、場所の後ろを、見分けられる分だけ付ける（全部を付けると、途中で切れて同じに見える）。 */
export function projectLabel({ id, name, path }: Project, all: Project[]): string {
  const same = all.filter((other) => other.id !== id && other.name === name);
  if (!same.length) return name;
  const end = (path: string, count: number) => path.split('/').slice(-count).join('/');
  let count = 1;
  while (end(path, count) !== path && same.some((other) => end(other.path, count) === end(path, count))) count++;
  return `${name} (${end(path, count)})`;
}
