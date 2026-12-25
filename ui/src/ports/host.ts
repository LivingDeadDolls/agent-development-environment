import type { Status } from '../domain/layout.ts';
import type { MessageTable } from '../domain/translate.ts';

/** メニューかショートカットで選ばれた操作。名前は crates/app-core/src/shortcuts.rs の OPERATIONS と同じ。プラグインのコマンドは `<プラグイン>.<コマンド>` */
export type MenuCommand =
  | 'settings'
  | 'tab-new'
  | 'pane-close'
  | 'file-open'
  | 'file-save'
  | 'find'
  | 'panel-search'
  | 'screen-clear'
  | 'text-bigger'
  | 'text-smaller'
  | 'text-reset'
  | 'terminal-reset'
  | 'sidebar'
  | 'projects-fold'
  | 'split-right'
  | 'split-down'
  | 'focus-left'
  | 'focus-right'
  | 'focus-up'
  | 'focus-down'
  | 'pane-zoom'
  | 'pane-equalize'
  | 'panel'
  | 'panel-files'
  | 'panel-outline'
  | 'panel-changes'
  | 'panel-ports'
  | 'task-rename'
  | 'task-note'
  | 'task-pin'
  | 'task-archive'
  | 'task-snooze'
  | 'task-unread'
  | 'task-up'
  | 'task-down'
  | 'task-reveal'
  | 'task-stop'
  | 'task-remove'
  | 'tab-next'
  | 'tab-previous'
  | `tab-${1 | 2 | 3 | 4 | 5 | 6 | 7 | 8}`
  | 'tab-last'
  | 'task-next'
  | 'task-previous'
  | 'task-back'
  | 'task-forward'
  | 'terminals'
  | 'worktrees'
  | 'browser-new'
  | 'page-address'
  | 'page-reload'
  | 'page-back'
  | 'page-forward'
  | 'page-pick'
  | 'page-zoom-in'
  | 'page-zoom-out'
  | 'page-zoom-reset'
  | 'page-devtools'
  | 'page-history'
  | 'browser-split'
  | 'palette'
  | 'task-new'
  | 'project-add'
  | 'project-clone'
  | 'project-new'
  | 'quick-edit'
  | 'welcome'
  /** 操作ではなく、⌘Q の 1 回目が打たれた（2 回で終わる設定のとき） */
  | 'quit-again'
  | `${string}.${string}`;

/** 画面の外（CLI など）からの頼みや、裏で進めていることで変わったもの。icon は、一覧に出すプロジェクトの画像。show は、そのタスクを画面に出す。project は、wantedProject のものを選ぶ。made は、worktree ができたが、起点が古いか、写せなかったものがある。形は crates/app-core/src/commands.rs の Change */
export type Change = { kind: 'board' } | { kind: 'made'; stale: boolean; incomplete: boolean } | { kind: 'icon'; project: number } | { kind: 'config' } | { kind: 'layout'; task: number } | { kind: 'show'; task: number } | { kind: 'project' } | { kind: 'panel' } | { kind: 'review'; task: number };

/** このアプリの外のターミナルで使うための、コマンドのリンク。形は crates/app-core/src/outside.rs の CommandLink */
export interface CommandLink {
  /** 置く所 */
  path: string;
  /** もう置いてある */
  ready: boolean;
  /** 別のものがあるので、置けない */
  taken: boolean;
}

/** 中のプログラムの状態か、CLI から出した知らせ。形は crates/app-core/src/notices.rs の Notice */
export interface Notice {
  /** 同じものは、新しいものに替わる。openNotice に渡す */
  id: string;
  /** 中のプログラムの状態。CLI から出したものなら null */
  status: Status | null;
  /** CLI から出したもののタイトル。状態の知らせなら空 */
  title: string;
  project: string;
  task: string;
  /** 空のことがある */
  detail: string;
}

/** アプリそのものとやりとりする口。 */
export interface HostPort {
  /** 今の設定の言語の、文言の表 */
  messages(): Promise<MessageTable>;
  /** アプリの版 */
  version(): Promise<string>;
  /** それぞれの日本語の読み。`rogu in wo naosu` のような、単語ごとのローマ字 */
  readings(texts: string[]): Promise<string[]>;
  /** 予期しないエラーを、調べるための記録に残す。失敗しても reject しない */
  logError(message: string): Promise<void>;
  /** メニューかショートカットで選ばれた操作を受け取る。返した口で外す */
  onMenu(act: (command: MenuCommand) => void): () => void;
  /** メニューにある操作をする。メニューで選んだときと同じく、onMenu に届く（「完全に終了」のように、画面の外でするものもある） */
  act(operation: string): void;
  /** 次に打たれるキーを 1 つ、ショートカットにもターミナルにも渡さずに受け取る（`cmd+shift+t` のような文字）。stopKeys か、次の nextKeys で取りやめると null */
  nextKeys(): Promise<string | null>;
  stopKeys(): void;
  /** 日本語などの変換を始めた・終えた。その間の ⌘ の付かないキーは、ショートカットにしない */
  composing(on: boolean): void;
  /** 画面の外から変わったものを受け取る。返した口で外す */
  onChange(act: (change: Change) => void): () => void;
  /** アプリの中に出す知らせを受け取る。返した口で外す */
  onNotice(act: (notice: Notice) => void): () => void;
  /** macOS の通知が押された。続けて、そのタブかタスクを出す変更が onChange に届く。返した口で外す */
  onNoticeOpened(act: () => void): () => void;
  /** 知らせのタブかタスクを画面に出す。もう無ければ Message で reject する */
  openNotice(id: string): Promise<void>;
  /** タブ（`<タスク>.<ペイン>`）を画面に出す。もう無ければ Message で reject する */
  showTab(tab: string): Promise<void>;
  /** 通知の許可を変える、システム設定の画面を開く */
  openNoticeSettings(): void;
  /** どのフォルダも読めるようにする（フルディスクアクセス）、システム設定の画面を開く */
  openAccessSettings(): void;
  /** 外から頼まれた、画面で選ぶプロジェクト。1 度だけ返る。無ければ null */
  wantedProject(): Promise<number | null>;
  /** 外のターミナルのためのリンクの、今の様子 */
  commandLink(): Promise<CommandLink>;
  /** 置くか、外す。macOS がパスワードを聞くことがある。取りやめたら、変わらない様子を返す。失敗したら Message で reject する */
  setCommandLink(on: boolean): Promise<CommandLink>;
  /** クリップボードに文字を入れる */
  copy(text: string): void;
  /** フォーカスのある所に、クリップボードの中身を貼り付ける（paste の出来事が届く） */
  paste(): void;
  /** 文字を、利用者が選んだファイルに保存する。name は、初めに入れておく名前。選ばずに閉じたら、何もしない。失敗したら Message で reject する */
  saveText(name: string, text: string): Promise<void>;
  /** クリップボードに、ファイルそのもの（絶対パス）を入れる */
  copyFiles(files: string[]): void;
  /** クリップボードに入っているファイルの、絶対パス。無ければ空 */
  pastedFiles(): Promise<string[]>;
  /** ファイル（絶対パス）を、ほかのアプリへも渡せるドラッグを始める。マウスを押している間に呼ぶ。このアプリの上で離すと、onDrop に届く */
  dragFiles(files: string[]): void;
  /** ファイルを持ったマウスが、窓の上のどこにいるかを受け取る。窓から出たら null。離したら、onDrop だけが届く。返した口で外す */
  onDrag(act: (at: { x: number; y: number } | null) => void): () => void;
  /** クリップボードにあるファイル（Finder でコピーしたものなど）の絶対パス。文字が無く、画像だけなら、一時ファイルにしたもの。どちらも無ければ空 */
  clipboardFiles(): Promise<string[]>;
  /** 落とされたファイルのうち、すぐ消えるもの（撮ったばかりのスクリーンショットの札など）を、残る所に写す。渡した順に、使うパスを返す */
  keepFiles(paths: string[]): Promise<string[]>;
  /** Finder などから落とされたファイルの絶対パスと、落ちた所を受け取る。返した口で外す */
  onDrop(act: (paths: string[], x: number, y: number) => void): () => void;
}
