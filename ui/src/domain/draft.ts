/** 送る前の指示と、それに付けるもの。形は crates/chat/src/draft.rs と同じ。 */

/** 指示に付けたもの。中身は別に読む */
export type Attachment = { id: number; name: string } & (
  | { type: 'image'; width: number; height: number; bytes: number; path: string | null }
  /** 場所だけを渡し、エージェントが読む */
  | { type: 'file'; path: string; folder: boolean }
  /** 抜き出した文。uri は元の場所で、無ければ空。brief は初めの部分、note は利用者のコメント */
  | { type: 'excerpt'; source: Source; uri: string; brief: string; lines: number; bytes: number; note: string }
);

/** 抜き出した元。page は Web ページ、reply はエージェントの返事、secret は秘密の値の置き場所（値は入っていない） */
export type Source = 'file' | 'diff' | 'terminal' | 'page' | 'reply' | 'text' | 'secret';

/** 会話の入力欄に付ける文脈。ほかの画面は、app/context.ts の getAttach で渡す。形は crates/app-core/src/drafts.rs の Context */
export interface Context {
  source: Source;
  /** 出す名前。無ければ、at の終わりの部分（`a.rs:3-10`） */
  name?: string;
  /** 元の場所。作業フォルダから見たパスと行（`src/a.rs:3-10`）か、URL */
  at?: string;
  text: string;
  /** 利用者のコメント */
  note?: string;
  /** 一緒に付ける画像（base64） */
  image?: string;
}

/** エージェントが、指示として受け取れるもの */
export interface Takes {
  images: boolean;
  /** 指示とは分けた文。受け取れなければ、指示の後ろにつなげて渡る */
  texts: boolean;
}

/** `/` で呼べるもの。エージェント自身のコマンドと、スキル */
export interface Command {
  /** 頭の / は付かない */
  name: string;
  detail: string;
  /** 続けて書くものの説明。無ければ空 */
  hint: string;
}

/** 候補を出す所。from から to までを、選んだものに置き換える。query は、記号の後に打った文字 */
export interface Trigger {
  kind: 'command' | 'file';
  from: number;
  to: number;
  query: string;
}

/** 打った所から、どこまでさかのぼって見るか。長い下書きでも、打つたびに全部を見ないように */
const FAR = 300;
/** `@` のすぐ前にあれば、ファイルを指しているのではない（メールアドレス、`npm i a@1` など） */
const JOINED = /[\w.%+/-]/;

/** 打っている所で、候補を出すか。日本語入力のまま打った ＠ と ／ も、同じに扱う。 */
export function triggerAt(text: string, caret: number): Trigger | null {
  const start = Math.max(0, caret - FAR);
  const before = text.slice(start, caret);
  const to = caret + /^[^\s"@＠]*/.exec(text.slice(caret, caret + FAR))![0].length;
  // コマンドは、指示の先頭だけ（エージェントが、そこしか見ない）
  if (start === 0 && /^[/／]\S*$/.test(before)) return { kind: 'command', from: 0, to, query: before.slice(1) };
  const at = /[@＠](?:"[^"\n]*|[^\s"@＠]*)$/.exec(before)?.index;
  if (at === undefined || JOINED.test(text[start + at - 1] ?? '')) return null;
  return { kind: 'file', from: start + at, to, query: before.slice(at + 1).replace('"', '') };
}

/** 見つけたファイル（paths）の入っているフォルダのうち、名前が query で始まるもの。ファイルの検索はフォルダを返さないので、ここで足す。 */
export function foldersOf(paths: string[], query: string): string[] {
  const name = query.slice(query.lastIndexOf('/') + 1).toLowerCase();
  if (!name) return [];
  const above = (path: string) => path.split('/').slice(0, -1).map((_, i, parts) => parts.slice(0, i + 1).join('/'));
  const own = (folder: string) => folder.slice(folder.lastIndexOf('/') + 1).toLowerCase();
  const found = new Set(paths.flatMap(above).filter((folder) => own(folder).startsWith(name)));
  return [...found].toSorted((a, b) => a.length - b.length);
}

/** 指示の中での、ファイルの指し方。path は、作業フォルダから見たもの。空白や、文の続きと見分けられない文字があれば、囲む。 */
export const mentionOf = (path: string): string => (/[\s"'(),;、。，．「」（）]/.test(path) ? `@"${path}"` : `@${path}`);
