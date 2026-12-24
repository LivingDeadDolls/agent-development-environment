import type { Added, Board, Port, Project, TaskChange, View } from '../domain/workspace.ts';

/** プロジェクトとタスクの一覧。失敗したら Message で reject する。 */
export interface WorkspacePort {
  board(): Promise<Board>;
  /** フォルダを選んでもらい、一覧に足す。選ばずに閉じたら null */
  addProject(): Promise<Project | null>;
  /** 並べ替え、変えた後の一覧を返す。index は、自分を除いた並びでの場所 */
  moveProject(project: number, index: number): Promise<Board>;
  /** 表示名を変え、変えた後の一覧を返す。空なら、フォルダの名前に戻す */
  renameProject(project: number, name: string): Promise<Board>;
  /** 一覧に出す画像を選んでもらい、変えた後の一覧を返す。選ばずに閉じたら null */
  chooseProjectIcon(project: number): Promise<Board | null>;
  /** 一覧に出す画像を、自動で探すものに戻し、変えた後の一覧を返す */
  resetProjectIcon(project: number): Promise<Board>;
  /** 一覧に出す画像の URL。無ければ null */
  projectImage(project: number): Promise<string | null>;
  /** タスクだけの作業フォルダ（worktree）を作れるプロジェクトか */
  canHaveWorktrees(project: number): Promise<boolean>;
  /** worktree は、作る worktree のブランチの名前。空なら自動で付ける。null なら作らない */
  addTask(project: number, title: string, worktree: string | null): Promise<Added>;
  /** 名前を変え、変えた後の一覧を返す。空なら、中の会話の題に合わせる */
  renameTask(task: number, title: string): Promise<Board>;
  /** ピン留めなどを変え、変えた後の一覧を返す。もう無いタスクは飛ばす */
  changeTasks(tasks: number[], change: TaskChange): Promise<Board>;
  /** 並んでいる順のまま、before の前（null なら、最後）に動かし、変えた後の一覧を返す */
  moveTasks(tasks: number[], before: number | null): Promise<Board>;
  /** 中のターミナルを全部止める。タブは残り、開くと新しいシェルで始まる */
  stopTasks(tasks: number[]): Promise<void>;
  /** 空なら、グループから外す。変えた後の一覧を返す */
  groupProject(project: number, group: string): Promise<Board>;
  /** それぞれのタスクの作業フォルダで、今選んでいるブランチ */
  branches(): Promise<[task: number, branch: string][]>;
  /** 中で動いているものが待ち受けているポート。調べるのに 0.3 秒ほどかかる */
  ports(): Promise<Port[]>;
  /** そのポートを開いているプロセスを終わらせる */
  stopPort(pid: number, port: number): Promise<void>;
  /** 覚えてある、サイドバーの見せ方。無い項目もある（前の版が保存したもの）。まだ覚えていなければ null */
  view(): Promise<Partial<View> | null>;
  saveView(view: View): Promise<void>;
  /** 次に起動したときに開くタスクとして覚え、未読の印を消す */
  openTask(task: number): Promise<void>;
  /** ターミナルも止め、worktree も消す。keep なら、worktree は残す */
  removeTask(task: number, keep: boolean): Promise<void>;
  /** 中のタスクも消し、ターミナルも止める。フォルダには触らない */
  removeProject(project: number): Promise<void>;
}
