/** 端末の大きさ（文字の数）。 */
export interface TerminalSize {
  cols: number;
  rows: number;
  /** 全体の大きさ（px） */
  width: number;
  height: number;
}

/** ターミナルから届くものを受け取る側。 */
export interface TerminalSink {
  /**
   * 直前までの出力。画面をまっさらにしてから、続けて描く。付いたときに必ず最初に届き、描くのが遅れて途中を飛ばしたときにも届く。
   * unseen はまだどの画面にも渡していない分（その中の端末への問い合わせには答える。seen の中のものには、もう答えてある）
   */
  redraw(seen: Uint8Array, unseen: Uint8Array, drawn: () => void): void;
  /** 続きの出力。文字の途中で切れていることがある。描き終えたら drawn を呼ぶ（呼ばないと、遅れているとみなされて届かなくなる） */
  data(bytes: Uint8Array, drawn: () => void): void;
  /** シェルが終わった */
  exit(): void;
  /** 頼まれて、シェルを止めた（CLI の task stop）。自分で終わったのと違い、ペインは残す */
  stopped(): void;
  /** シェルを持つ裏のプロセスごと無くなった */
  lost(): void;
}

export interface TerminalSession {
  /** reply は、端末が自動で答えたもの。同じシェルを 2 つの画面で見ているとき、二重に答えないように分ける */
  write(data: Uint8Array, reply: boolean): void;
  resize(size: TerminalSize): void;
  /** 画面を外す。シェルは止めない */
  detach(): void;
}

export interface TerminalPort {
  /**
   * タブのシェルに画面を付ける。まだ無ければ起動する。終わっていたら、最後の画面と終わりが届くだけで、
   * restart のときだけ新しく起動する。失敗したら Message で reject する
   */
  open(task: number, pane: number, size: TerminalSize, restart: boolean, sink: TerminalSink): Promise<TerminalSession>;
  /** 出力に書かれたもののうち、本当にあるファイルかフォルダ。相対パスは、中のプログラムが今いるフォルダと、タスクのフォルダから見る */
  findFiles(task: number, pane: number, texts: string[]): Promise<boolean[]>;
  /** 出力にあるリンク（URL かファイルのパス）を開く。at は、パスに付いていた行と桁。失敗したら Message で reject する */
  openLink(task: number, pane: number, link: string, at: number[]): Promise<void>;
  /** clear は、画面と流れた分を消す。reset は、落ちたプログラムなどが変えたままの、入力の形と表示を元に戻す。tab は `<タスク>.<ペイン>`。失敗したら Message で reject する */
  tidy(tab: string, how: 'clear' | 'reset'): Promise<void>;
  /** 前のバージョンのために開けなかったとき、その相手を、中の作業ごと止める。失敗したら Message で reject する */
  replaceHost(): Promise<void>;
}
