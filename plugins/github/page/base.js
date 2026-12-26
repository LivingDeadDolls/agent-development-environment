// ページの土台。文、日付、スクリプトの呼び方、開いている間の読み直し
import { cloneElement, h, render } from './vendor/preact.js';
import { useEffect, useRef, useState } from './vendor/hooks.js';
import htm from './vendor/htm.js';

export const html = htm.bind(h);

let texts = {};
let lang = 'en';

/** 使う文を決める（begin が呼ぶ。試験では直に） */
export function speak(all, language) {
  lang = language in all ? language : 'en';
  texts = all[lang];
}

/** 文。{名前} に値を入れる。{count|file|files} は、count が 1 かどうかで選ぶ */
export function t(key, values = {}) {
  const text = texts[key];
  if (text === undefined) throw new Error(`no text: ${key}`);
  return text.replace(/\{(\w+)(?:\|([^|}]*)\|([^|}]*))?\}/g, (_, name, one, many) => (one === undefined ? (values[name] ?? '') : Number(values[name]) === 1 ? one : many));
}

/** ページを始める。言語はアプリが、開いた後に付ける */
export async function begin(view) {
  const root = document.documentElement;
  const all = await (await fetch('/texts.json')).json();
  const page = await view();
  // 言語が変わっても、開いた詳細や書きかけの文はそのままにする。
  const show = () => {
    if (!root.lang) return;
    speak(all, root.lang);
    render(cloneElement(page, {}), document.body);
  };
  new MutationObserver(show).observe(root, { attributeFilter: ['lang'] });
  show();
}

const UNITS = [['year', 31536000], ['month', 2592000], ['week', 604800], ['day', 86400], ['hour', 3600], ['minute', 60]];
/** 今からどれだけ前か（「3 時間前」） */
export function ago(time, now = Date.now()) {
  if (!time) return '';
  const seconds = (now - (typeof time === 'number' ? time * 1000 : Date.parse(time))) / 1000;
  const [unit, length] = UNITS.find(([, length]) => seconds >= length) ?? ['second', 1];
  if (unit === 'second') return t('just-now');
  return new Intl.RelativeTimeFormat(lang, { numeric: 'always', style: 'short' }).format(-Math.floor(seconds / length), unit);
}
/** 日付と時刻。乗せたときの説明に出す */
export const when = (time) => (time ? new Intl.DateTimeFormat(lang, { dateStyle: 'medium', timeStyle: 'short' }).format(typeof time === 'number' ? time * 1000 : Date.parse(time)) : '');
/** かかった時間（「2 分 10 秒」）。end が無ければ、今まで */
export function took(start, end) {
  if (!start) return '';
  const seconds = Math.max(0, Math.round(((end ? Date.parse(end) : Date.now()) - Date.parse(start)) / 1000));
  const [hours, minutes] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60];
  return hours ? t('took-hours', { hours, minutes }) : minutes ? t('took-minutes', { minutes, seconds: seconds % 60 }) : t('took-seconds', { seconds });
}
export const number = (value) => new Intl.NumberFormat(lang).format(value);

/** 並びを逆にする文字と、見えない文字。題やブランチの名前でも、見たものと中身が違わないように除く。絵文字をつなぐもの（U+200D・U+FE0F）は残す */
const HIDDEN = /[\u00ad\u061c\u200b\u200c\u200e\u200f\u202a-\u202e\u2060-\u206f\ufeff\u{e0000}-\u{e007f}]/gu;
export function clean(value) {
  if (typeof value === 'string') return value.replace(HIDDEN, '');
  if (Array.isArray(value)) return value.map(clean);
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key, one]) => [key, clean(one)]));
  return value;
}

/** 読む（load.pl）。most は、保存してあるものを使ってよい秒数。'kept' なら、聞かずに、保存してあるものだけ */
export async function load(most, name, ...words) {
  try {
    return clean(JSON.parse(await plugin.run('load', most, name, ...words)));
  } catch (e) {
    return { problem: { kind: 'failed', text: e.message } };
  }
}

/** ほかのことをする（コマンド）。失敗は、そのまま投げる */
export const run = (command, ...words) => plugin.run(command, ...words);
/** 書いている途中のもの（名前 → その間に変わった、次に書く値） */
const writing = new Map();
/** 覚える（keep.pl）。打つたびに呼んでよい。書いている間に変わったら、終わった後に、最後のものだけを書く */
export async function keep(name, value) {
  if (writing.has(name)) return void writing.set(name, [value]);
  writing.set(name, [value]);
  try {
    while (writing.get(name).length) {
      const [next] = writing.get(name).splice(0);
      await run('keep', name, JSON.stringify(next));
    }
  } finally {
    writing.delete(name);
  }
}
/** ブラウザーで開く */
export const browse = (url) => run('browse', url);

/**
 * 見えている間、決めた間隔で読み直す。返すのは { here, said, at, problem, busy, reload }。
 * pace は、返事から、次に聞くまでの秒数を決めるもの。先に、保存してあるものを出す。
 */
export function useLoad(pace, name, ...words) {
  const key = JSON.stringify([name, ...words]);
  const [got, setGot] = useState({ key });
  const [busy, setBusy] = useState(false);
  const reload = useRef(async () => {});
  useEffect(() => {
    let live = true;
    let asking = null;
    let next = 0;
    const ask = (most) => {
      if (!live) return;
      // 途中のものは、書き込む前の返事かもしれないので、読み直しを頼まれたら、終わった後に、もう一度聞く
      if (asking) return most === 0 ? asking.then(() => ask(0)) : asking;
      asking = (async () => {
        setBusy(true);
        const answer = await load(most, name, ...words);
        asking = null;
        if (!live) return;
        setBusy(false);
        // 上限に当たったら、戻るまで聞かない。ほかの理由なら、直した（ログインした、つながった）ことに気づけるように、少し待って聞く
        const { problem } = answer;
        next = problem?.until ? problem.until * 1000 : Date.now() + 1000 * (problem ? 20 : pace(answer));
        setGot({ key, ...answer });
      })();
      return asking;
    };
    reload.current = () => ask(0);
    void (async () => {
      const kept = await load('kept', name, ...words);
      if (live && kept.said) setGot({ key, ...kept });
      // ほかのページ（サイドパネルとタブなど）が聞いたばかりなら、それを使う
      await ask(10);
    })();
    // 隠れている間は、聞かない。戻ったときに、古ければ聞く
    const timer = setInterval(async () => {
      if (Date.now() >= next && !asking && (await plugin.visible())) void ask(10);
    }, 2000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [key]);
  // 別のものに替えた直後は、前のものを出さない
  return { ...(got.key === key ? got : {}), busy, reload: () => reload.current() };
}
