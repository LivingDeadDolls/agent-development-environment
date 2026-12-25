// PR と Issue から、タスクを始める。もうそのタスクがあれば、それを開く
import { useEffect, useState } from './vendor/hooks.js';
import { tell, useKept } from './act.js';
import { useAsk } from './ask.js';
import { html, load, run, t, useLoad } from './base.js';
import { isLinked, linkItem } from './links.js';
import { Button, Dialog } from './parts.js';

/** その PR か Issue のタスク。つなげたもの、無ければ、PR のブランチで作業しているもの */
export function taskOf(one, tasks) {
  const same = ({ number, repo }) => number === one.number && repo.toLowerCase() === one.repository.nameWithOwner.toLowerCase();
  const linked = ({ links }) => links.find(same);
  const own = one.__typename === 'PullRequest' ? one.headRefName : null;
  // フォークの main など、同じ名前のブランチとは取り違えない。つながりから外したものも、そのタスクのものではない
  const at = tasks.find((task) => linked(task) && !linked(task).off) ?? (own && !one.isCrossRepository && own !== one.baseRefName ? tasks.find((task) => task.branch === own && !linked(task)) : null);
  return at ?? null;
}

/** 新しいブランチの名前。「issue-7-login」。題が英数字でなければ、番号だけ */
export function branchFor({ number, title }) {
  const words = title.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40).replace(/-+$/, '');
  return `issue-${number}${/[a-z]/.test(words) ? `-${words}` : ''}`;
}

/** タスクを作って始める。branch は、Issue のときに作るブランチで、無ければ、プロジェクトのフォルダで作業する */
export const startTask = async ({ one, place, project, title = titleOf(one), agent = '', prompt = '', branch }) => {
  const pull = one.__typename === 'PullRequest';
  const link = { view: pull ? 'pull' : 'issue', host: place.host, repo: place.repo, number: one.number, title: one.title };
  const work = pull ? { pull: { number: one.number, branch: one.headRefName, base: one.baseRefName, fork: one.isCrossRepository, home: one.headRepository?.nameWithOwner } } : { branch };
  const [, note] = (await run('start', JSON.stringify({ project, title: title.trim(), link, agent, prompt, ...work }))).trim().split('\n');
  // 手元のブランチが古いままのときなど
  if (note) tell(note, true);
};
const titleOf = (one) => `#${one.number} ${one.title}`;

/** 新しいタスクで、一緒に始められるもの。ターミナルと、画面のある会話。[{ id: 「task add --agent」に渡す名前, name }] */
export const startersOf = (agents) => [...agents.filter(({ prompt }) => prompt).map(({ id, name }) => ({ id, name })), ...agents.filter(({ chat }) => chat).map(({ id, name }) => ({ id: `chat.${id}`, name: t('to-chat', { name }) }))];

/** ほかの人のフォークのコードを取り出すときの注意 */
export const Fork = ({ one }) => one.__typename === 'PullRequest' && one.isCrossRepository && !one.viewerDidAuthor && html`<p class="note warning">${t('start-fork', { repo: one.headRepository?.nameWithOwner ?? t('nobody') })}</p>`;

/** 始める画面 */
function Start({ one, place, known, onClose }) {
  const pull = one.__typename === 'PullRequest';
  const { projects } = known;
  const agents = startersOf(known.agents);
  const [look, setLook] = useKept('start', { agent: agents[0]?.id ?? '', own: true });
  const [title, setTitle] = useState(titleOf(one));
  const [branch, setBranch] = useState(pull ? one.headRefName : branchFor(one));
  const [project, setProject] = useState(projects[0].id);
  // 前に選んだエージェントが、もう使えないことがある
  const agent = agents.some(({ id }) => id === look.agent) ? look.agent : '';
  const own = pull || look.own !== false;
  const read = async () => {
    const { said, problem } = await load(60, 'source', place.host, one.id);
    if (!said?.data?.node) throw new Error(problem?.text ?? t('problem-gone'));
    return new Map([['body', `${one.title}\n\n${said.data.node.body}`]]);
  };
  const ask = useAsk({ kind: pull ? 'pull' : 'issue', one, items: [{ id: 'body', title: t('given-body'), detail: one.title }], read });
  const send = async () => {
    await startTask({ one, place, project, title, agent, prompt: agent ? ask.text : '', branch: own ? branch.trim() : undefined });
    if (agent) ask.keep();
  };
  const field = (label, input) => html`<label>${label}${input}</label>`;
  return html`
    <${Dialog} title=${t('start-title', { number: one.number })} submit=${t('start-submit')} disabled=${!title.trim() || (own && !branch.trim()) || (agent && !ask.text)} run=${send} onClose=${onClose}>
      ${field(t('task-name'), html`<input value=${title} onInput=${(event) => setTitle(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />`)}
      ${projects.length > 1 && field(t('project'), html`<select onChange=${(event) => setProject(Number(event.currentTarget.value))}>${projects.map(({ id, name }) => html`<option value=${id} selected=${id === project}>${name}</option>`)}</select>`)}
      ${!pull && html`<label class="check"><input type="checkbox" checked=${own} onChange=${(event) => setLook({ ...look, own: event.currentTarget.checked })} />${t('own-worktree')}</label>`}
      ${!pull && own && field(t('new-branch'), html`<input value=${branch} onInput=${(event) => setBranch(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />`)}
      ${agents.length > 0 && field(t('agent'), html`<select onChange=${(event) => setLook({ ...look, agent: event.currentTarget.value })}><option value="" selected=${!agent}>${t('agent-none')}</option>${agents.map(({ id, name }) => html`<option value=${id} selected=${id === agent}>${name}</option>`)}</select>`)}
      ${agent && ask.fields}
      <${Fork} one=${one} />
      <p class="note">${t(`will-start-${pull ? 'pull' : own ? 'issue' : 'here'}`, { branch: pull ? one.headRefName : branch, project: projects.find(({ id }) => id === project)?.name ?? '' })}</p>
    <//>
  `;
}

const openTask = (task) => run('start', JSON.stringify({ task })).catch((e) => tell(e.message, true));

/** 一覧の行から始める。もうあるタスクなら、開く */
export function StartNow({ one, place, onClose }) {
  const [known, setKnown] = useState(null);
  useEffect(() => {
    void (async () => {
      const { said, problem } = await load(0, 'tasks', place.host, place.repo);
      const task = said && taskOf(one, said.tasks);
      if (said?.projects.length && !task) return setKnown(said);
      if (task) await openTask(task.id);
      else tell(problem?.text ?? t('no-project'), true);
      onClose();
    })();
  }, []);
  return known && html`<${Start} one=${one} place=${place} known=${known} onClose=${onClose} />`;
}

/** 始めるか、もうあるタスクを開くボタンと、今のタスクにつなぐ行。{ button, items, dialog }。そのリポジトリのプロジェクトが無ければ、ボタンは出さない */
export function useStart({ one, place, primary }) {
  const { said: known, here, reload } = useLoad(() => 30, 'tasks', place.host, place.repo);
  const [asking, setAsking] = useState(false);
  const items = [here?.task && linkItem({ one, place, linked: isLinked(one, place, here.links), reload })];
  if (!known?.projects.length) return { items };
  const task = taskOf(one, known.tasks);
  const press = () => (task ? void openTask(task.id) : setAsking(true));
  return {
    items,
    button: html`<${Button} primary=${primary} label=${task ? t('open-task') : t('start-task')} onClick=${press} />`,
    dialog: asking && html`<${Start} one=${one} place=${place} known=${known} onClose=${() => (setAsking(false), void reload())} />`,
  };
}
