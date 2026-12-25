// ページの土台。文、日付、スクリプトの呼び方、開いている間の読み直し
import { h, render } from './vendor/preact.js';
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
  const language = await new Promise((done) => {
    const look = () => root.lang && done(root.lang);
    new MutationObserver(look).observe(root, { attributeFilter: ['lang'] });
    look();
  });
  speak(await (await fetch('/texts.json')).json(), language);
  render(await view(), document.body);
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
/** 日付（2031-01-03）だけのもの */
export const dayOf = (date, how = { dateStyle: 'medium' }) => new Intl.DateTimeFormat(lang, { ...how, timeZone: 'UTC' }).format(Date.parse(date));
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
    const said = JSON.parse(await plugin.run('load', most, name, ...words));
    // 直すために読む元の文は、1 文字も変えない（見えない文字で、わざと @ を効かなくしていることがある）
    return name === 'source' ? said : clean(said);
  } catch (e) {
    return { problem: { kind: 'failed', text: e.message } };
  }
}

/** ほかのことをする（コマンド）。失敗は、そのまま投げる */
export const run = (command, ...words) => plugin.run(command, ...words);
/** 書いている途中のもの（名前 → { left: その間に頼まれた、次に書くもの（id → 値）, done: 全部を書き終えるまで }） */
const writing = new Map();
/** 覚える（keep.pl）。打つたびに呼んでよい。書いている間に変わったら、終わった後に、id ごとに最後のものだけを書く。id が無ければ、全体 */
function hold(name, id, value, words) {
  const now = writing.get(name);
  if (now) return now.left.set(id, value), now.done;
  const left = new Map([[id, value]]);
  const done = (async () => {
    try {
      while (left.size) {
        const some = [...left];
        left.clear();
        await run('keep', name, ...words(some));
      }
    } finally {
      writing.delete(name);
    }
  })();
  writing.set(name, { left, done });
  return done;
}
/** 覚えてあるもの。無ければ null。書いている途中なら、終わってから読む（送り終えて消す前の文を、次の欄に出さないように） */
export async function kept(name) {
  await writing.get(name)?.done.catch(() => {});
  return JSON.parse((await run('keep', name)) || 'null');
}
export const keep = (name, value) => hold(name, '', value, ([[, last]]) => [JSON.stringify(last)]);
/** 覚えた並びの、1 つを足す・替える（row が null なら外す）。1 回の呼び出しで行うので、すぐ離れても残り、ほかのタブが足したものも残る */
export const keepRow = (name, id, row) => hold(name, id, row, (some) => ['--rows', JSON.stringify(some)]);
/** ブラウザーで開く */
export const browse = (url) => run('browse', url);

/**
 * 見えている間、決めた間隔で読み直す。返すのは { here, said, at, problem, busy, reload }。先に、保存してあるものを出す。
 * pace は、返事から、次に聞くまでの秒数を決めるもの。もう変わらないもの（決まったコミットの差分など）なら、秒数。その間は聞き直さない。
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
    // ほかのページ（サイドパネルとタブなど）が聞いたばかりなら、それを使う
    const fresh = typeof pace === 'number' ? pace : 10;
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
        // 上限に当たったら、戻るまで聞かない。ほかの理由なら、直した（サインインした、つながった）ことに気づけるように、少し待って聞く
        const { problem } = answer;
        next = problem?.until ? problem.until * 1000 : Date.now() + 1000 * (problem ? 20 : typeof pace === 'number' ? pace : pace(answer));
        // 聞けなくても、前に出していたものは残す
        setGot((before) => ({ ...(before.key === key ? before : {}), problem: undefined, ...answer, key }));
      })();
      return asking;
    };
    reload.current = () => ask(0);
    void (async () => {
      const kept = await load('kept', name, ...words);
      if (live && kept.said) setGot({ key, ...kept });
      await ask(fresh);
    })();
    // 隠れている間は、聞かない。戻ったときに、古ければ聞く
    const timer = setInterval(async () => {
      if (Date.now() >= next && !asking && (await plugin.visible())) void ask(fresh);
    }, 2000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [key]);
  // 別のものに替えた直後は、前のものを出さない
  return { ...(got.key === key ? got : {}), busy, reload: () => reload.current() };
}
