// エージェントに渡す文を作る。PR や Issue の文は、知らない人が書いたもの。指示と取り違えないように、いつも引用にする
import { clean, t } from './base.js';

/** 引用にする長さの上限（文字）。長い本文で、指示が埋もれないように。1 つの分と、全部の分 */
const [MOST, ALL] = [12000, 60000];

/** 各行の頭に「> 」を付ける。見えない文字は除く。区切りの文字（改行のほか、行と段落の区切り）で、引用から抜けられないように、行に分けてから付ける */
export function quoted(text, most = MOST) {
  const whole = clean(text ?? '').replace(/[\x00-\x08\x0b-\x1f\x7f-\x9f]/g, (letter) => (letter === '\r' ? '' : ' ')).trim();
  const short = whole.length > most ? `${whole.slice(0, most)}\n…` : whole;
  return short
    .split(/[\n\u2028\u2029]/)
    .map((line) => `> ${line}`.trimEnd())
    .join('\n');
}

/** エージェントに渡す文。ask は利用者の指示、one は PR か Issue、items は一緒に渡す文（どれも引用にする） */
export function message(ask, one, items) {
  const about = `${t(`about-${one.__typename === 'PullRequest' ? 'pull' : 'issue'}`, { number: one.number })}: ${one.url}`;
  const most = Math.min(MOST, Math.floor(ALL / items.length));
  return `${[ask.trim(), about, ...(items.length ? [t('ask-quoted'), ...items.map((text) => quoted(text, most))] : [])].filter(Boolean).join('\n\n')}\n`;
}

const said = (id, bodies) => {
  const { author, body } = bodies.get(id) ?? {};
  return `${author?.login ?? t('nobody')}:\n${body ?? ''}`;
};

/** 行への会話。どの行のことかが分かるように、差分の終わりの何行かも付ける。bodies は、コメントの元の文（ID → { author, body }） */
export function threadText(thread, bodies) {
  const line = thread.line ?? thread.originalLine;
  const hunk = (thread.comments.nodes[0]?.diffHunk ?? '').split('\n').slice(-4).filter((row) => row && !row.startsWith('@@'));
  return [placeOf(thread, line), ...hunk.map((row) => `    ${row}`), ...thread.comments.nodes.map(({ id }) => `\n${said(id, bodies)}`)].join('\n');
}
/** 「src/login.ts:9-12」 */
export const placeOf = (thread, line = thread.line ?? thread.originalLine) => `${thread.path}${line ? `:${thread.startLine && thread.startLine !== line ? `${thread.startLine}-` : ''}${line}` : ''}`;

/** コメントかレビュー */
export const commentText = ({ id }, bodies) => said(id, bodies);

/** 落ちたチェック。log は、記録の読めるものだけ { step, lines } */
export function checkText({ group, name, url, detail }, log) {
  const lines = (log?.lines ?? []).slice(-60).map(({ text }) => text);
  return [`${group ? `${group} / ` : ''}${name}`, url, detail, log?.step && t('failed-step', { step: log.step }), ...lines].filter(Boolean).join('\n');
}
