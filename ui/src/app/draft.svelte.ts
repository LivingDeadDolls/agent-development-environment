import type { Way } from '../domain/chat.ts';
import type { Command, Context } from '../domain/draft.ts';
import type { Message } from '../domain/translate.ts';
import type { ChatPort } from '../ports/chat.ts';
import { toMessage } from './to-message.ts';

/** 打つのが止まってから、書き留めるまで（ミリ秒） */
const SETTLE = 300;
/** 会話ごとの、書き留めている途中のもの。頼んだ順に届くようにする（追い越されると、送った文が、書きかけに戻ってしまう） */
const writing = new Map<number, Promise<unknown>>();
/** 書き留め終わるまで待つ。すぐに開き直したときに、古い文を読まないように */
export const written = (chat: number): Promise<unknown> => writing.get(chat) ?? Promise.resolve();

/** 1 つの会話の、書きかけの指示。文は、打っている間はここが持ち、落ち着いたら core が覚える。付けたものは、いつも core が持つ（View）。 */
export class Draft {
  text = $state('');
  /** `/` で呼べるもの。エージェントが動くと届く */
  commands = $state.raw<Command[]>([]);
  /** 画像の変換などを待っている、付けるものの数 */
  adding = $state(0);
  /** 付け終わるのを待って、送ろうとしている */
  sending = $state(false);
  readonly #chat: number;
  readonly #port: ChatPort;
  readonly #fail: (error: Message) => void;
  /** core が覚えている文 */
  #kept = '';
  #timer = 0;
  /** 付けている途中のものが、全部付いたか */
  #added: Promise<boolean> = Promise.resolve(true);

  constructor(chat: number, port: ChatPort, fail: (error: Message) => void) {
    this.#chat = chat;
    this.#port = port;
    this.#fail = fail;
  }

  start(text: string): void {
    this.text = this.#kept = text;
  }

  /** 打つたびに呼ぶ。 */
  touch(): void {
    clearTimeout(this.#timer);
    if (this.text !== this.#kept) this.#timer = window.setTimeout(() => this.flush(), SETTLE);
  }

  /** すぐに書き留める。 */
  flush(): void {
    clearTimeout(this.#timer);
    const { text } = this;
    if (text === this.#kept) return;
    this.#kept = text;
    void this.#inTurn(() => this.#port.keep(this.#chat, text)).catch((e) => this.#fail(toMessage(e)));
  }

  #inTurn<T>(act: () => Promise<T>): Promise<T> {
    const done = written(this.#chat).then(act);
    writing.set(this.#chat, done.catch(() => {}));
    return done;
  }

  /** 外から届いた文を、後ろに足す。 */
  insert(text: string): void {
    this.text = [this.text.trimEnd(), text].filter(Boolean).join('\n');
    this.touch();
  }

  async #add(act: () => Promise<void>): Promise<void> {
    this.adding++;
    const adding = act().then(
      () => true,
      (e) => (this.#fail(toMessage(e)), false),
    );
    this.#added = Promise.all([this.#added, adding]).then((all) => all.every(Boolean));
    await adding;
    // この後に送るなら、付けられなかったことは、もう見えている
    if (!--this.adding) this.#added = Promise.resolve(true);
  }
  /** ファイルかフォルダ（絶対パス）を付ける。 */
  addFiles = (paths: string[]): Promise<void> => this.#add(() => this.#port.attachFiles(this.#chat, paths));
  /** 抜き出した文を付ける。 */
  quote = (context: Context): Promise<void> => this.#add(async () => void (await this.#port.attach({ to: String(this.#chat) }, context)));
  /** 秘密の値を、会話に残さずに付ける。 */
  addSecret = (name: string, value: string): Promise<void> => this.#add(() => this.#port.attachSecret(this.#chat, name, value));
  /** ファイルになっていない画像を付ける。 */
  addImage = (image: File): Promise<void> => this.#add(async () => this.#port.attachImage(this.#chat, image.name, await base64(image)));
  /** 付けている途中のものと、書き留めている途中のものが、済むまで待つ。 */
  async settle(): Promise<void> {
    await this.#added;
    this.flush();
    await written(this.#chat);
  }
  /** 選んでもらって付ける。 */
  choose = async (): Promise<void> => {
    const paths = await this.#port.chooseAttachments();
    if (paths.length) await this.addFiles(paths);
  };

  /** 書きかけを、付けたものごと取っておく。 */
  shelve = (): Promise<void> => this.#swap(async (text) => (await this.#port.shelve(this.#chat, text), ''));
  /** 取っておいた at 番目を戻す。今の書きかけは、代わりに取っておく。 */
  unshelve = (at: number): Promise<void> => this.#swap((text) => this.#port.unshelve(this.#chat, at, text));
  /** いくつかのエージェントに送って、空にする。作ったタスクの番号を返す。送れなければ reject する。 */
  async sendToMany(agents: string[]): Promise<number[]> {
    await this.settle();
    const tasks = await this.#inTurn(() => this.#port.sendToMany(this.#chat, this.text, agents));
    this.text = this.#kept = '';
    return tasks;
  }

  /** 書きかけの文を渡して、代わりに返ってきたものを入れる。待つ間に打った続きは、後ろに残す。 */
  async #swap(act: (text: string) => Promise<string>): Promise<void> {
    this.flush();
    const { text } = this;
    const added = this.#added;
    this.text = this.#kept = '';
    let next = text;
    try {
      next = this.#kept = await this.#inTurn(async () => (await added, act(text)));
    } catch (e) {
      this.#fail(toMessage(e));
    }
    this.text = [next, this.text].filter(Boolean).join('\n');
    this.touch();
  }

  /** 送る。付けている途中のものがあれば、終わるのを待つ。送れなければ、打ったものを戻して false を返す。 */
  async send(way: Way = {}): Promise<boolean> {
    // 待つ間にアプリが終わっても、文が残るように
    this.flush();
    const { text } = this;
    const added = this.#added;
    this.text = this.#kept = '';
    this.sending = true;
    // 列に並んだまま待つ。待つ間に打った続きは、送った後に書き留められる
    const sent = await this.#inTurn(async () => (await added) && (await this.#port.sendDraft(this.#chat, text, way), true)).catch((e) => (this.#fail(toMessage(e)), false));
    this.sending = false;
    if (sent) return true;
    // 待つ間に打った続きは、後ろに残す
    this.text = [text, this.text].filter(Boolean).join('\n');
    this.touch();
    return false;
  }
}

function base64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).replace(/^.*?,/, ''));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}
