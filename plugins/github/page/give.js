// エージェントに送る画面。落ちたチェック・会話・競合を、指示を付けて、動いているものか、新しく始めるものに渡す
import { createContext } from './vendor/preact.js';
import { useEffect, useState } from './vendor/hooks.js';
import { lightly, tell, useKept } from './act.js';
import { useAsk } from './ask.js';
import { html, load, run, t } from './base.js';
import { checkText, commentText, placeOf, threadText } from './hand.js';
import { Dialog, Problem } from './parts.js';
import { checksOf } from './pull.js';
import { branchFor, Fork, startersOf, startTask, taskOf } from './start.js';

/** エージェントに送る操作を、画面の中の部品に配る。{ talks(会話かコメント), checks(), conflict(files) }。無ければ、送るボタンを出さない */
export const Giving = createContext(null);

/** 本文の HTML から、一覧に出す短い文 */
const plain = (source) => new DOMParser().parseFromString(source, 'text/html').body.textContent.replace(/\s+/g, ' ').trim().slice(0, 200);
const brief = ({ author, bodyHTML }) => `${author?.login ?? t('nobody')}: ${plain(bodyHTML)}`;

const isComment = (one) => ['IssueComment', 'PullRequestReview'].includes(one?.__typename) && !!one.bodyHTML;

/** 渡せる会話とコメント。only（会話かコメント）があれば、それだけを選んでおく。無ければ、解決していない会話の全部 */
export function talksOf(one, only) {
  const threads = (one.reviewThreads?.nodes ?? []).filter(({ id, isResolved, comments }) => (!isResolved || id === only?.id) && comments.nodes.length);
  const comments = (one.timelineItems?.nodes ?? []).filter(isComment);
  // 「以前のやり取り」を読んで出したものは、one には無い
  if (isComment(only) && !comments.some(({ id }) => id === only.id)) comments.unshift(only);
  const rows = [
    ...threads.map((thread) => ({ id: thread.id, thread, title: html`<code>${placeOf(thread)}</code>`, detail: brief(thread.comments.nodes[0]), off: !!only })),
    ...comments.map((comment) => ({ id: comment.id, comment, title: t('given-comment'), detail: brief(comment), off: true })),
    { id: one.id, comment: one, title: t('given-body'), detail: plain(one.bodyHTML ?? ''), off: true },
  ].map((row) => (row.id === only?.id ? { ...row, off: false } : row));
  return [...rows.filter(({ off }) => !off), ...rows.filter(({ off }) => off)];
}
/** その元の文を、まとめて読む。id → 渡す文 */
export async function readTalks(rows, host) {
  const ids = rows.flatMap(({ thread, comment }) => (thread ? thread.comments.nodes.map(({ id }) => id) : [comment.id]));
  const { said, problem } = await load(60, 'bodies', host, ...ids);
  if (!said) throw new Error(problem.text);
  const bodies = new Map(said.map((one) => [one.id, one]));
  return new Map(rows.map(({ id, thread, comment }) => [id, thread ? threadText(thread, bodies) : commentText(comment, bodies)]));
}

/**
 * 送れる所。その PR か Issue の仕事をしているエージェント（tab）、今のタスクで、ほかの仕事をしているもの（here）、新しく始めるもの（agent がある）。
 * here は、このページのあるタスク。mine なら、いつもそのタスクのこと（サイドパネル）。別のタスクのものには、where（その名前）が付く
 */
export function placesOf({ projects, tasks, agents }, here, one, mine) {
  const live = tasks.filter(({ away }) => !away);
  const now = live.find(({ id }) => id === here.task);
  const own = one.__typename === 'PullRequest' && !one.isCrossRepository && one.headRefName === here.branch && one.headRefName !== one.baseRefName;
  // いくつものタスクにつないであれば、今のタスク
  const task = mine || own ? now : taskOf(one, now ? [now, ...live] : live);
  const where = task !== now ? task?.title : undefined;
  const tabs = (key, some, more) => (some?.tabs ?? []).map(({ tab, name, status }) => ({ key, value: tab, tab, name, status, ...more }));
  const starts = task
    ? agents.flatMap(({ id, name, prompt, chat }) => [prompt && { key: 'new', value: `new ${id}`, name, agent: id, task: task.id, where }, chat && { key: 'chat', value: `chat ${id}`, name, agent: id, task: task.id, chat: true, where }])
    : startersOf(agents).map(({ id, name }) => ({ key: 'task', value: `new ${id}`, name, agent: id }));
  return [...tabs('tab', task, { where }), ...(now !== task ? tabs('here', now) : []), ...(task || projects.length ? starts : [])].filter(Boolean);
}
/** 初めに選んでおく所。agent は、前に始めたもの。ほかの仕事をしているエージェントは、利用者が選んだときだけ */
export function usualOf(places, agent) {
  const free = places.filter(({ status }) => status !== 'blocked');
  const starts = free.filter((one) => one.agent);
  return free.find(({ key }) => key === 'tab') ?? starts.find((one) => one.agent === agent) ?? starts[0] ?? free[0];
}

function Give({ kind, items, read, one, place, mine, write, onClose }) {
  const ask = useAsk({ kind, one, items, read });
  const [look, setLook] = useKept('start', {});
  const [known, setKnown] = useState(null);
  const [to, setTo] = useState(null);
  const [settle, setSettle] = useState(false);
  useEffect(() => {
    let live = true;
    void load(0, 'tasks', place.host, place.repo).then((answer) => live && setKnown(answer));
    return () => (live = false);
  }, []);
  const places = known?.said ? placesOf(known.said, known.here, one, mine) : [];
  const at = places.find(({ value }) => value === to) ?? usualOf(places, look.agent);
  /** 送った後に、解決済みにできる会話 */
  const threads = items.filter(({ id, thread }) => thread?.viewerCanResolve && ask.chosen.has(id));
  const send = async () => {
    const { tab, agent, task, chat } = at;
    if (tab || task) await run('give', JSON.stringify(tab ? { tab, text: ask.text } : { task, agent, chat, text: ask.text }));
    else await startTask({ one, place, project: known.said.projects[0].id, agent, prompt: ask.text, branch: branchFor(one) });
    ask.keep();
    if (agent) setLook({ ...look, agent });
    // 新しいタスクで始めたときは、startTask が知らせる
    if (tab || task) tell(t('given', { name: at.name }));
    // もう送ったので、解決済みにできなくても、送り直させない
    if (settle) for (const { thread } of threads) await lightly(write('resolve', { thread: thread.id, on: true }));
  };
  return html`
    <${Dialog} title=${t('give-title')} submit=${t('give-submit')} disabled=${!ask.text || !at || (kind === 'talks' && !ask.chosen.size)} run=${send} onClose=${onClose}>
      ${known?.problem && !known.said && html`<${Problem} problem=${known.problem} onRetry=${() => void load(0, 'tasks', place.host, place.repo).then(setKnown)} />`}
      ${!known && html`<p class="note">${t('loading')}</p>`}
      ${known?.said && !places.length && html`<p class="note warning">${t('give-nobody')}</p>`}
      ${at && html`<label>${t('give-to')}<select onChange=${(event) => setTo(event.currentTarget.value)}>${places.map(({ key, value, name, status, where }) => html`<option key=${value} value=${value} selected=${value === at.value} disabled=${status === 'blocked'}>${t(`to-${key}`, { name })}${where ? t('in-task', { task: where }) : ''}${status === 'blocked' ? t('blocked-now') : ''}</option>`)}</select></label>`}
      ${ask.fields}
      ${threads.length > 0 && html`<label class="check"><input type="checkbox" checked=${settle} onChange=${(event) => setSettle(event.currentTarget.checked)} />${t('give-settle')}</label>`}
      ${settle && threads.length > 0 && html`<p class="note">${t('will-settle', { count: threads.length, repo: place.repo, number: one.number })}</p>`}
      ${at?.key === 'task' && html`<${Fork} one=${one} /><p class="note">${t(`will-start-${one.__typename === 'PullRequest' ? 'pull' : 'issue'}`, { branch: one.headRefName ?? branchFor(one), project: known.said.projects[0].name })}</p>`}
    <//>
  `;
}

/** エージェントに送る操作。{ giving: Giving に渡すもの, dialog }。mine は、いつも今のタスクのこと（サイドパネル）か */
export function useGive({ one, place, mine, write }) {
  const [what, setWhat] = useState(null);
  /** only は、選んでおく会話かコメント。full は、会話まで読んだもの（サイドパネルの返事には、会話の中身が無い） */
  const talks = (only, full = one) => {
    const items = talksOf(full, only);
    setWhat({ kind: 'talks', items, read: () => readTalks(items, place.host) });
  };
  const checks = () => {
    const failed = checksOf(one).filter(({ state }) => state === 'failed');
    const items = failed.map((check) => ({ id: check.id, title: `${check.group ? `${check.group} / ` : ''}${check.name}`, detail: check.detail }));
    // 記録は大きいので、初めのいくつかだけ
    const read = async () => new Map(await Promise.all(failed.map(async (check, i) => [check.id, checkText(check, check.job && i < 5 ? (await load(86400, 'log', place.host, place.repo, check.job)).said : null)])));
    setWhat({ kind: 'checks', items, read });
  };
  const conflict = (files) => {
    const items = files.length ? [{ id: 'files', title: t('conflict-files'), detail: files.join('、') }] : [];
    setWhat({ kind: 'conflict', items, read: async () => new Map([['files', `${t('conflict-files')}:\n${files.join('\n')}`]]) });
  };
  return { giving: { talks, checks, conflict }, dialog: what && html`<${Give} ...${what} one=${one} place=${place} mine=${mine} write=${write} onClose=${() => setWhat(null)} />` };
}
