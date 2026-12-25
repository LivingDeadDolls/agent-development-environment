// PR と Issue から、タスクを始める。もうそのタスクがあれば、それを開く
import { useEffect, useState } from './vendor/hooks.js';
import { tell, useKept } from './act.js';
import { html, load, run, t, useLoad } from './base.js';
import { quoted } from './hand.js';
import { Area, Button, Dialog } from './parts.js';

/** その PR か Issue のタスク。つなげたもの、無ければ、PR のブランチで作業しているもの */
export function taskOf(one, tasks) {
  const same = ({ number, repo }) => number === one.number && repo.toLowerCase() === one.repository.nameWithOwner.toLowerCase();
  const own = one.__typename === 'PullRequest' ? one.headRefName : null;
  // フォークの main など、同じ名前のブランチとは取り違えない
  const at = tasks.find(({ links }) => links.some(same)) ?? (own && !one.isCrossRepository && own !== one.baseRefName ? tasks.find(({ branch }) => branch === own) : null);
  return at ?? null;
}

/** 新しいブランチの名前。「issue-7-login」。題が英数字でなければ、番号だけ */
export function branchFor({ number, title }) {
  const words = title.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40).replace(/-+$/, '');
  return `issue-${number}${/[a-z]/.test(words) ? `-${words}` : ''}`;
}

/** エージェントへの、初めの指示。本文は、ほかの人が書いたものと分かるように、引用にする */
export const askFor = (one, body) => {
  const pull = one.__typename === 'PullRequest';
  return `${t(`ask-${pull ? 'pull' : 'issue'}`, { number: one.number })}\n${one.url}\n\n${t('ask-quoted')}\n${quoted(`${one.title}\n\n${body}`)}\n`;
};

/** 始める画面 */
function Start({ one, place, known, onClose }) {
  const pull = one.__typename === 'PullRequest';
  const { projects, agents } = known;
  const [look, setLook] = useKept('start', { agent: agents[0]?.id ?? '', own: true });
  const [title, setTitle] = useState(`#${one.number} ${one.title}`);
  const [branch, setBranch] = useState(pull ? one.headRefName : branchFor(one));
  const [project, setProject] = useState(projects[0].id);
  const [prompt, setPrompt] = useState(null);
  // 前に選んだエージェントが、もう使えないことがある
  const agent = agents.some(({ id }) => id === look.agent) ? look.agent : '';
  const own = pull || look.own;
  useEffect(() => {
    let live = true;
    void load(60, 'source', place.host, one.id).then(({ said }) => live && setPrompt((before) => before ?? askFor(one, said?.data?.node?.body ?? '')));
    return () => (live = false);
  }, []);
  const send = async () => {
    const link = { view: pull ? 'pull' : 'issue', host: place.host, repo: place.repo, number: one.number, title: one.title };
    const said = await run(
      'start',
      JSON.stringify({ project, title: title.trim(), link, agent, prompt, ...(pull ? { pull: { number: one.number, branch: one.headRefName, base: one.baseRefName, fork: one.isCrossRepository, home: one.headRepository?.nameWithOwner } } : own ? { branch: branch.trim() } : {}) }),
    );
    const [, note] = said.trim().split('\n');
    if (note) tell(note, true);
  };
  const field = (label, input) => html`<label>${label}${input}</label>`;
  return html`
    <${Dialog} title=${t('start-title', { number: one.number })} submit=${t('start-submit')} disabled=${!title.trim() || (own && !branch.trim()) || (agent && prompt === null)} run=${send} onClose=${onClose}>
      ${field(t('task-name'), html`<input value=${title} onInput=${(event) => setTitle(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />`)}
      ${projects.length > 1 && field(t('project'), html`<select onChange=${(event) => setProject(Number(event.currentTarget.value))}>${projects.map(({ id, name }) => html`<option value=${id} selected=${id === project}>${name}</option>`)}</select>`)}
      ${!pull && html`<label class="check"><input type="checkbox" checked=${own} onChange=${(event) => setLook({ ...look, own: event.currentTarget.checked })} />${t('own-worktree')}</label>`}
      ${!pull && own && field(t('new-branch'), html`<input value=${branch} onInput=${(event) => setBranch(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />`)}
      ${agents.length > 0 && field(t('agent'), html`<select onChange=${(event) => setLook({ ...look, agent: event.currentTarget.value })}><option value="" selected=${!agent}>${t('agent-none')}</option>${agents.map(({ id, name }) => html`<option value=${id} selected=${id === agent}>${name}</option>`)}</select>`)}
      ${agent && field(t('prompt'), html`<${Area} value=${prompt ?? ''} onInput=${setPrompt} disabled=${prompt === null} rows="6" most=${260} />`)}
      ${pull && one.isCrossRepository && !one.viewerDidAuthor && html`<p class="note warning">${t('start-fork', { repo: one.headRepository?.nameWithOwner ?? t('nobody') })}</p>`}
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

/** 始めるか、もうあるタスクを開くボタン。{ button, dialog }。そのリポジトリのプロジェクトが無ければ、出さない */
export function useStart({ one, place, primary }) {
  const { said: known, reload } = useLoad(() => 30, 'tasks', place.host, place.repo);
  const [asking, setAsking] = useState(false);
  if (!known?.projects.length) return {};
  const task = taskOf(one, known.tasks);
  const press = () => (task ? void openTask(task.id) : setAsking(true));
  return {
    button: html`<${Button} primary=${primary} label=${task ? t('open-task') : t('start-task')} onClick=${press} />`,
    dialog: asking && html`<${Start} one=${one} place=${place} known=${known} onClose=${() => (setAsking(false), void reload())} />`,
  };
}
