/** 端末の大きさ（文字の数）。 */
export interface TerminalSize {
  cols: number;
  rows: number;
}

/** ターミナルから届くものを受け取る側。 */
export interface TerminalSink {
  /** 出力。文字の途中で切れていることがある。earlier は、画面を付ける前までの出力（最初に必ず 1 回、空でも届く） */
  data(bytes: Uint8Array, earlier: boolean): void;
  /** シェルが終わった */
  exit(): void;
}

export interface TerminalSession {
  write(data: string): void;
  resize(size: TerminalSize): void;
  /** 画面を外す。シェルは止めない */
  detach(): void;
}

export interface TerminalPort {
  /** タスクのシェルに画面を付ける。動いていなければ起動する。失敗したら Message で reject する */
  open(task: number, size: TerminalSize, sink: TerminalSink): Promise<TerminalSession>;
}
