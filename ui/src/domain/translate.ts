import { FluentBundle, FluentNumber, FluentResource, type FluentVariable } from '@fluent/bundle';
import type { MessageCall } from './messages.gen.ts';

/** 文言の表 1 つ。先に渡したものから順に引く。 */
export interface MessageLayer {
  locale: string;
  /** Fluent（.ftl）の中身 */
  source: string;
}

/** 人に見せる文（kernel の Message）。core のエラーもこの形で届く。 */
export interface Message {
  key: string;
  args?: Record<string, string | number>;
}

/** 画面が決めた文を Message にする。キーと値は t() と同じ型で確かめる。 */
export function message(...call: MessageCall): Message {
  const [key, args] = call as [string, Message['args']?];
  return { key, args };
}

/** 画面のコードが使う口。キーと差し込む値は ja.ftl から作った型で確かめる。 */
export type Translate = (...call: MessageCall) => string;
/** 外（core・プラグイン）から届いたキーを引く口。数は整数だけ（kernel の Arg と同じ）。 */
export type Format = (key: string, args?: Record<string, string | number>) => string;

/**
 * キーが無い・値が足りない表は飛ばし、どの表でも作れなければキーをそのまま返す。
 * 描画のたびに同期で引くので、Rust（crates/message）と同じ処理を持つ。crates/message/tests/cases.json を共有する。
 */
export function createFormat(layers: MessageLayer[]): Format {
  const bundles = layers.filter(({ locale }) => isLocale(locale)).map(({ locale, source }) => {
    // 制御文字を入れると、コピーした文字に見えない文字が混ざる
    const bundle = new FluentBundle(locale, { useIsolating: false, functions: { NUMBER: unsupported, DATETIME: unsupported } });
    bundle.addResource(new FluentResource(source), { allowOverrides: true });
    return bundle;
  });
  return (key, args = {}) => {
    const values = Object.fromEntries(Object.entries(args).map(([k, v]) => [k, toVariable(v)]));
    for (const bundle of bundles) {
      const pattern = bundle.getMessage(key)?.value;
      if (!pattern) continue;
      const errors: Error[] = [];
      const text = bundle.formatPattern(pattern, values, errors);
      if (errors.length === 0) return text;
    }
    return key;
  };
}

/** 正しい書き方（en-US など）だけを受ける。Rust と採否をそろえるため。 */
function isLocale(locale: string): boolean {
  try {
    return new Intl.Locale(locale).baseName === locale;
  } catch {
    return false;
  }
}

/** Rust 側に無い関数。使った文は、値が足りないときと同じく次の表に回す。 */
function unsupported(): never {
  throw new Error('unsupported');
}

// shortcut: Rust 側が言語ごとの数の書式（桁区切り）を持たないので、こちらも付けない。大きい数を見せるときに両方へ足す
class PlainNumber extends FluentNumber {
  toString() {
    return String(this.value);
  }
}

const toVariable = (v: string | number): FluentVariable => (typeof v === 'number' ? new PlainNumber(v) : v);
