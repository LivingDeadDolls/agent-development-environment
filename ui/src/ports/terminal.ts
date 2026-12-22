/** 端末の大きさ（文字の数）。 */
export interface TerminalSize {
  cols: number;
  rows: number;
}

/** ターミナルから届くものを受け取る側。 */
export interface TerminalSink {
  /**
   * 出力。文字の途中で切れていることがある。描き終えたら drawn を呼ぶ（呼ばないと、遅れているとみなされて届かなくなる）。
   * earlier は直前までの出力で、画面をまっさらにしてから描く。動いているシェルに付けたときと、描くのが遅れて途中を飛ばしたときに届く
   */
  data(bytes: Uint8Array, earlier: boolean, drawn: () => void): void;
  /** シェルが終わった */
  exit(): void;
}

export interface TerminalSession {
  write(data: Uint8Array): void;
  resize(size: TerminalSize): void;
  /** 画面を外す。シェルは止めない */
  detach(): void;
}

export interface TerminalPort {
  /** タスクのシェルに画面を付ける。動いていなければ起動する。失敗したら Message で reject する */
  open(task: number, size: TerminalSize, sink: TerminalSink): Promise<TerminalSession>;
}
