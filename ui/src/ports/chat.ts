import type { Change, Detail, Listed, Numbered } from '../domain/chat.ts';

/** エージェントとの会話。失敗したら Message で reject する。 */
export interface ChatPort {
  /** 会話に付く。今の状態と最後のほうのやり取りが最初に、続けて変わったものが届く。返した口で外す（エージェントは止まらない） */
  listen(chat: number, hear: (change: Change) => void): Promise<() => void>;
  /** before 番より前のやり取りを、新しいほうから 1 画面分。番号の順。もう無ければ空 */
  items(chat: number, before: number): Promise<Numbered[]>;
  /** 道具の呼び出しの中身 */
  detail(chat: number, number: number): Promise<Detail | null>;
  /** エージェントが動いていなければ、動かす */
  wake(chat: number): Promise<void>;
  /** エージェントに足りないものをインストールして、動かす。終わるまで待つ */
  setUp(chat: number): Promise<void>;
  /** 指示を送る。作業の途中なら、順番を待つ */
  send(chat: number, text: string): Promise<void>;
  /** 止める。送っていなかった指示を返す。止めている途中なら、強制的に止める */
  stop(chat: number): Promise<string[]>;
  /** やり取りの number 番の確認か質問に答える。許可なら選択肢の番号、質問なら欄ごとの値。質問に答えないなら null */
  answer(chat: number, number: number, answer: unknown): Promise<void>;
  /** エージェントが選ばせるもの（モデルなど）の値を変える */
  choose(chat: number, option: string, value: string | boolean): Promise<void>;
  /** タスクの会話の全部 */
  list(task: number): Promise<Listed[]>;
}
