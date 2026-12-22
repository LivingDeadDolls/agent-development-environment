import { FluentBundle, FluentNumber, FluentResource, type FluentVariable } from '@fluent/bundle';
import type { MessageArgs } from './message-keys.gen.ts';

/** 文言の表 1 つ。先に渡したものから順に引く。 */
export interface MessageLayer {
  locale: string;
  /** Fluent（.ftl）の中身 */
  source: string;
}

export type MessageKey = keyof MessageArgs;
/** 画面のコードが使う口。キーと差し込む値は ja.ftl から作った型で確かめる。 */
export type Translate = <K extends MessageKey>(key: K, ...args: keyof MessageArgs[K] extends never ? [] : [MessageArgs[K]]) => string;
/** 外（core・プラグイン）から届いたキーを引く口。 */
export type Format = (key: string, args?: Record<string, string | number>) => string;

/**
 * キーが無い・値が足りない表は飛ばし、どの表でも作れなければキーをそのまま返す。
 * 描画のたびに同期で引くので、Rust（crates/message）と同じ処理を持つ。crates/message/tests/cases.json を共有する。
 */
export function createFormat(layers: MessageLayer[]): Format {
  const bundles = layers.map(({ locale, source }) => {
    // 制御文字を入れると、コピーした文字に見えない文字が混ざる
    const bundle = new FluentBundle(locale, { useIsolating: false });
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

// shortcut: Rust 側が桁区切りを付けないので、こちらも付けない。大きい数を見せるときに両方へ足す
const toVariable = (v: string | number): FluentVariable =>
  typeof v === 'number' ? new FluentNumber(v, { useGrouping: false, maximumFractionDigits: 20 }) : v;
