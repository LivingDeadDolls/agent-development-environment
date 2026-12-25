import type { Change, Detail, Listed, Numbered, Plan, Way } from '../domain/chat.ts';
import type { Context } from '../domain/draft.ts';

/** エージェントとの会話。失敗したら Message で reject する。 */
export interface ChatPort {
  /** 会話に付く。今の状態と最後のほうのやり取りが最初に、続けて変わったものが届く。返した口で外す（エージェントは止まらない）。within は、見るサブエージェントの番号。会話そのものなら null */
  listen(chat: number, within: number | null, hear: (change: Change) => void): Promise<() => void>;
  /** before 番より前のやり取りを、新しいほうから 1 画面分。番号の順。もう無ければ空 */
  items(chat: number, within: number | null, before: number): Promise<Numbered[]>;
  /** text が入っているかもしれないやり取り。番号の順で、多すぎれば、新しいほうの 1,000 個だけ。どこに入っているかは、domain/chat-find.ts で決める */
  find(chat: number, text: string): Promise<Numbered[]>;
  /** 道具の呼び出しの中身 */
  detail(chat: number, number: number): Promise<Detail | null>;
  /** エージェントが動いていなければ、動かす */
  wake(chat: number): Promise<void>;
  /** エージェントに足りないものをインストールして、動かす。終わるまで待つ */
  setUp(chat: number): Promise<void>;
  /** 書きかけの指示を、付けたものと一緒に送る */
  sendDraft(chat: number, text: string, way: Way): Promise<void>;
  /** 書きかけの文を覚える */
  keep(chat: number, text: string): Promise<void>;
  /** 書きかけの指示を、付けたものごと取っておく */
  shelve(chat: number, text: string): Promise<void>;
  /** 取っておいた at 番目を書きかけに戻し、その文を返す。今の書きかけ（text）があれば、代わりに取っておく */
  unshelve(chat: number, at: number, text: string): Promise<string>;
  /** 書きかけの指示を、付けたものと一緒に、いくつかのエージェントに送る。相手ごとに、worktree のあるタスクを作って、その番号を返す */
  sendToMany(chat: number, text: string, agents: string[]): Promise<number[]>;
  /** 書きかけの指示に、ファイルかフォルダ（絶対パス）を付ける */
  attachFiles(chat: number, paths: string[]): Promise<void>;
  /** 書きかけの指示に、ファイルになっていない画像（base64）を付ける */
  attachImage(chat: number, name: string, data: string): Promise<void>;
  /** 付けるファイルを選んでもらう。選ばずに閉じたら空 */
  chooseAttachments(): Promise<string[]>;
  detach(chat: number, id: number): Promise<void>;
  /** 文脈を、送らずに入力欄に付ける。会話を決めなければ、タスクで使っているもの（無ければ開く）。付けた会話のタブを返す */
  attach(to: { task: number } | { to: string }, context: Context): Promise<string>;
  /** 秘密の値を、会話に残さずに付ける（値はファイルに置き、場所だけを渡す） */
  attachSecret(chat: number, name: string, value: string): Promise<void>;
  /** エージェントに頼まれた秘密の値を渡す。断るなら null */
  answerSecret(chat: number, id: number, value: string | null): Promise<void>;
  /** 付けた、抜き出した文 */
  text(chat: number, id: number): Promise<string | null>;
  /** 抜き出した文に付けたコメントを変える */
  annotate(chat: number, id: number, note: string): Promise<void>;
  /** 付けた画像の URL。small なら、小さいもの */
  image(chat: number, id: number, small: boolean): Promise<string | null>;
  /** before 番より前に送った指示を、新しいほうから 1 回分。番号の順。もう無ければ空 */
  sent(chat: number, before: number): Promise<Numbered[]>;
  /** 待っている指示を変える。place は 0 から。now は、今すぐ渡す */
  requeue(chat: number, waiting: number, change: { text?: string; place?: number; now?: boolean }): Promise<void>;
  /** 待っている指示を取り消す */
  unqueue(chat: number, waiting: number): Promise<void>;
  /** 待っている指示を、1 つにまとめる */
  merge(chat: number): Promise<void>;
  /** 待っている指示を直している間、送らずに待ってもらう。null なら、直すのをやめた */
  hold(chat: number, waiting: number | null): Promise<void>;
  /** 止まった作業を続ける。待っている指示があれば、それを送る */
  resume(chat: number): Promise<void>;
  /** やり取りの number 番が入っている往復までを写した、新しい会話を作って、その番号を返す */
  fork(chat: number, number: number): Promise<number>;
  /** 相手（プラグイン）を替える。作業の途中なら、終わってから。今の相手を選ぶと、替えるのをやめる */
  switchAgent(chat: number, agent: string): Promise<void>;
  /** 同じ相手・同じ選択（モデルなど）の、新しい会話を作って、その番号を返す */
  again(chat: number): Promise<number>;
  /** 会話の要点を引き継ぐ、新しい会話を作って、その番号を返す */
  hand(chat: number, agent: string): Promise<number>;
  /** 横で質問する会話を、右に並べて開いて、その番号を返す。元の作業は止まらない */
  side(chat: number): Promise<number>;
  /** 最後の返事を、元の会話の入力欄に足す */
  bring(chat: number): Promise<void>;
  /** 契約の枠を使い切った会話を、枠が戻ったら続けるか */
  waitForQuota(chat: number, on: boolean): Promise<void>;
  /** 会話を戻すと変わるファイル。記録が無ければ null。number は、どの指示の前まで戻すか。null なら、前に戻したのを、元に戻す */
  plan(chat: number, number: number | null): Promise<Plan | null>;
  /** 会話を戻す。files は、一緒に戻すファイル、seen は、それを決めたときの様子。返すのは、戻した指示の文と、戻せなかったファイル */
  move(chat: number, number: number | null, files: string[], seen: string): Promise<{ text: string; left: string[] }>;
  /** 会話を前に出す。閉じてあれば、タブで開く */
  show(chat: number): Promise<void>;
  /** 会話を要約させて、短くする */
  compact(chat: number): Promise<void>;
  /** エージェントの記憶だけを消す。やり取りは残る */
  clear(chat: number): Promise<void>;
  /** エージェントを起動し直す */
  restart(chat: number): Promise<void>;
  /** 会話を消す。出ているタブは閉じる */
  remove(chat: number): Promise<void>;
  /** 止める。送っていなかった指示を返す。止めている途中なら、強制的に止める */
  stop(chat: number): Promise<string[]>;
  /** サブエージェント（やり取りの number 番）だけを止める */
  stopSubagent(chat: number, number: number): Promise<void>;
  /** やり取りの number 番の確認か質問に答える。許可なら選択肢の番号、質問なら欄ごとの値。質問に答えないなら null */
  answer(chat: number, number: number, answer: unknown): Promise<void>;
  /** エージェントが選ばせるもの（モデルなど）の値を変える */
  choose(chat: number, option: string, value: string | boolean): Promise<void>;
  /** タスクが今いるブランチ。git で管理していないか、どのブランチにもいなければ null */
  branch(task: number): Promise<string | null>;
  /** タスクの会話の全部 */
  list(task: number): Promise<Listed[]>;
}
