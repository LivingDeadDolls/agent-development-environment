// PR を動かす操作。マージ・自動マージ・順番待ち・下書き・閉じる・戻す・ブランチの更新と削除・CI のやり直し。
// どれも、何がどこに起きるかを出してから、押したときに書き込む
import { useContext, useEffect, useState } from './vendor/hooks.js';
import { tell } from './act.js';
import { html, load, run, t, useLoad } from './base.js';
import { Giving } from './give.js';
import { Area, Button, Dialog, Menu } from './parts.js';
import { checksOf, mergeOf } from './pull.js';

const METHODS = { SQUASH: 'squashMergeAllowed', MERGE: 'mergeCommitAllowed', REBASE: 'rebaseMergeAllowed' };
/** そのリポジトリが許す、マージの方法。前に選んだもの、無ければ GitHub が勧めるものを先に */
export function methodsOf(place, before) {
  const allowed = Object.keys(METHODS).filter((one) => place[METHODS[one]]);
  const first = [before, place.viewerDefaultMergeMethod].find((one) => allowed.includes(one));
  return first ? [first, ...allowed.filter((one) => one !== first)] : allowed;
}

const COAUTHOR = /^\s*co-authored-by:/i;
/** 共同作成者の行（AI の名前など）を除く */
export const withoutCoauthors = (body) =>
  body
    .split('\n')
    .filter((line) => !COAUTHOR.test(line))
    .join('\n')
    .trim();

/** 書き込みを許されているか。読むだけの人には、押しても断られるボタンを出さない */
export const canWrite = (place) => ['WRITE', 'MAINTAIN', 'ADMIN'].includes(place.viewerPermission);

/** マージ・自動マージ・順番待ちの画面。how は now・auto・queue。pull は、開いたときのもの。moved は、その後に新しいコミットが届いたか */
function Merge({ how, host, pull, moved, place, write, look, onLook, onClose }) {
  const methods = methodsOf(place, look.method);
  const [method, setMethod] = useState(methods[0]);
  /** 方法ごとの、コミットに付ける文。読めなければ {}（GitHub が決めた文になる） */
  const [words, setWords] = useState(null);
  const [plain, setPlain] = useState(!!look.plain);
  const [remove, setRemove] = useState(!!look.removeBranch);
  const repo = pull.repository.nameWithOwner;
  const written = how !== 'queue' && method !== 'REBASE';
  useEffect(() => {
    let live = true;
    void load(60, 'merge', host, repo, pull.number).then(({ said }) => {
      const one = said?.data?.repository?.pullRequest;
      if (live) setWords(one ? { SQUASH: { title: one.squashTitle, body: one.squashBody }, MERGE: { title: one.mergeTitle, body: one.mergeBody } } : {});
    });
    return () => (live = false);
  }, []);
  const now = words?.[method];
  const change = (more) => setWords({ ...words, [method]: { ...now, ...more } });
  // GitHub が自動で消すリポジトリでは、こちらからは消さない
  const branch = pull.isCrossRepository || place.deleteBranchOnMerge ? null : pull.headRef;
  const send = async () => {
    onLook({ ...look, method, plain, removeBranch: remove });
    const message = written && now ? { title: now.title, body: plain ? withoutCoauthors(now.body) : now.body } : {};
    const { left } = await write('merge', { how, id: pull.id, oid: pull.headRefOid, method, ...message, ...(how === 'now' && remove && branch && branchOf(pull)) });
    tell(left ? `${t('merged-now')}\n${left}` : t(`merged-${how}`), !!left);
  };
  return html`
    <${Dialog} title=${t(`merge-title-${how}`, { number: pull.number })} submit=${t(`merge-submit-${how}`)} disabled=${moved || (written && !words)} run=${send} onClose=${onClose}>
      ${how !== 'queue' && html`<fieldset>${methods.map((one) => html`<label class="check" key=${one}><input type="radio" name="method" checked=${method === one} onChange=${() => setMethod(one)} /><span>${t(`method-${one.toLowerCase()}`)}<small>${t(`method-${one.toLowerCase()}-detail`)}</small></span></label>`)}</fieldset>`}
      ${written &&
      now &&
      html`
        <label>${t('commit-title')}<input value=${now.title} onInput=${(event) => change({ title: event.currentTarget.value })} autocomplete="off" spellcheck=${false} /></label>
        <label>${t('commit-body')}<${Area} value=${now.body} onInput=${(body) => change({ body })} rows="4" most=${220} /></label>
        ${now.body.split('\n').some((line) => COAUTHOR.test(line)) && html`<label class="check"><input type="checkbox" checked=${plain} onChange=${(event) => setPlain(event.currentTarget.checked)} />${t('without-coauthors')}</label>`}
      `}
      ${how === 'now' && branch && html`<label class="check"><input type="checkbox" checked=${remove} onChange=${(event) => setRemove(event.currentTarget.checked)} />${t('delete-branch-too', { branch: pull.headRefName })}</label>`}
      <p class="note">${t(`will-merge-${how}`, { repo, number: pull.number, base: pull.baseRefName })}${how === 'now' && place.deleteBranchOnMerge && !pull.isCrossRepository && html`<br />${t('will-delete-branch', { branch: pull.headRefName })}`}</p>
      ${moved && html`<p class="note warning">${t('moved-since-open')}</p>`}
    <//>
  `;
}

/** ブランチを消すときに渡すもの。フォークからの PR では、持ち主が違う */
const branchOf = (pull) => ({ ref: pull.headRef?.id, branch: pull.headRefName, 'head-repo': pull.headRepository?.nameWithOwner ?? pull.repository.nameWithOwner });

/** 確かめてから行う、1 つの操作の画面。name は文の頭（close など） */
export function Confirm({ name, values, danger, onRun, onClose, children }) {
  return html`<${Dialog} title=${t(`confirm-${name}-title`, values)} submit=${t(`confirm-${name}-submit`)} danger=${danger} run=${onRun} onClose=${onClose}><p>${t(`confirm-${name}-detail`, values)}</p>${children}<//>`;
}

/**
 * PR に今できる操作の名前。{ main, more }。main は、いちばん押してほしいもの（マージなど。無ければ null）、more は、メニューに入れるもの。
 * 許されていないものは、入れない
 */
export function actionsOf(pull, place) {
  const writes = canWrite(place);
  const open = pull.state === 'OPEN';
  const more = [];
  let main = null;
  if (open) {
    const conflicted = pull.mergeable === 'CONFLICTING';
    const ready = ['CLEAN', 'HAS_HOOKS', 'UNSTABLE'].includes(pull.mergeStateStatus) && !pull.isDraft && !conflicted;
    if (pull.isInMergeQueue) more.push('unqueue');
    else if (pull.autoMergeRequest) more.push('auto-off');
    if (pull.isDraft && pull.viewerCanUpdate) main = 'ready';
    else if (writes && !pull.isInMergeQueue && !pull.autoMergeRequest && !conflicted) {
      if (pull.isMergeQueueEnabled) main = 'queue';
      else if (ready) main = 'merge';
      else if (pull.viewerCanEnableAutoMerge) main = 'auto';
      if (main === 'merge' && pull.viewerCanEnableAutoMerge) more.push('auto');
    }
    if (pull.viewerCanUpdateBranch) more.push('update');
    if (!pull.isDraft && pull.viewerCanUpdate) more.push('draft');
    // 自分のフォークから出したものだけ、元のリポジトリの人に、書き足すのを許せる
    if (pull.isCrossRepository && pull.viewerDidAuthor) more.push(pull.maintainerCanModify ? 'maintain-off' : 'maintain-on');
    if (pull.viewerCanClose) more.push('close');
  }
  if (pull.state === 'CLOSED' && pull.viewerCanReopen) more.push('reopen');
  if (pull.state === 'MERGED' && writes) more.push('revert');
  if (!open && pull.headRef && pull.viewerCanDeleteHeadRef) more.push('delete-branch');
  return { main, more };
}

const ICONS = { auto: 'merged', 'auto-off': 'close', unqueue: 'close', update: 'reload', draft: 'draft', 'maintain-on': 'edit', 'maintain-off': 'edit', close: 'closed', reopen: 'open', revert: 'back', 'delete-branch': 'close' };
const DANGER = ['close', 'delete-branch'];

/** PR の操作。{ main, items, dialog }。main はボタン（無ければ null）、items はメニューに足す行、dialog は開いている確かめる画面 */
export function useActions({ host, pull, place, write, look, onLook }) {
  /** 開いている画面の名前と、開いたときの PR。読み直して中身が替わっても、見せたものを送る */
  const [open, setOpen] = useState(null);
  const { main, more } = actionsOf(pull, place);
  const HOW = { merge: 'now', auto: 'auto', queue: 'queue' };
  const { asking, shown = pull } = open ?? {};
  const setAsking = (asking) => setOpen({ asking, shown: pull });
  const { branch, 'head-repo': home } = branchOf(shown);
  // ブランチの操作は、そのブランチのあるリポジトリに起きる
  const values = { repo: ['delete-branch', 'update'].includes(asking) ? home : shown.repository.nameWithOwner, number: shown.number, base: shown.baseRefName, branch };
  /** 書き込みの名前と中身 */
  const WRITES = {
    ready: ['ready', { on: true }],
    draft: ['ready', { on: false }],
    'auto-off': ['merge', { how: 'auto-off' }],
    unqueue: ['merge', { how: 'unqueue' }],
    update: ['update', { oid: shown.headRefOid }],
    'maintain-on': ['edit', { kind: 'pull', maintainerCanModify: true }],
    'maintain-off': ['edit', { kind: 'pull', maintainerCanModify: false }],
    close: ['close', { on: true }],
    reopen: ['close', { on: false }],
    revert: ['revert', {}],
    'delete-branch': ['delete-branch', branchOf(shown)],
  };
  const send = async () => {
    const [act, fields] = WRITES[asking];
    await write(act, { id: shown.id, ...fields });
    if (asking === 'revert') tell(t('done-revert'));
  };
  const onClose = () => setOpen(null);
  return {
    main: main && html`<${Button} primary label=${t(`do-${main}`)} onClick=${() => setAsking(main)} />`,
    items: more.map((name, i) => ({ label: t(`do-${name}`), icon: ICONS[name], lined: i === 0, danger: DANGER.includes(name), onClick: () => setAsking(name) })),
    dialog: asking && (HOW[asking] ? html`<${Merge} how=${HOW[asking]} host=${host} pull=${shown} moved=${shown.headRefOid !== pull.headRefOid} place=${place} write=${write} look=${look} onLook=${onLook} onClose=${onClose} />` : html`<${Confirm} name=${asking} values=${values} danger=${DANGER.includes(asking)} onRun=${send} onClose=${onClose} />`),
  };
}

const runsOf = (pull, which) => [...new Set(checksOf(pull).filter((check) => check.run && which(check)).map(({ run }) => run))];
/** 落ちた GitHub Actions の実行と、全部の実行（番号） */
export const failedRuns = (pull) => runsOf(pull, ({ state }) => state === 'failed');
export const allRuns = (pull) => runsOf(pull, () => true);
/** 許可を待っている実行。初めての人や、自動のものが出した PR では、許可するまで動かず、チェックの一覧にも出ない */
export const heldRuns = (pull) => (pull.lastCommit?.nodes[0]?.commit.checkSuites.nodes ?? []).filter(({ conclusion, workflowRun }) => conclusion === 'ACTION_REQUIRED' && workflowRun).map(({ workflowRun }) => workflowRun.databaseId);

/** チェックのやり直しのメニュー */
export function Rerun({ pull, place, write }) {
  const [asking, setAsking] = useState(null);
  const [failed, every] = [failedRuns(pull), allRuns(pull)];
  if (!canWrite(place) || !every.length) return null;
  const running = checksOf(pull).some(({ state, run }) => state === 'running' && run);
  const repo = pull.repository.nameWithOwner;
  const send = async () => {
    await write('rerun', { repo, how: asking.how, runs: asking.runs });
    tell(t('done-rerun'));
  };
  const row = (how, runs) => runs.length > 0 && { label: t(`rerun-${how}`), icon: 'reload', disabled: running, detail: running ? t('rerun-wait') : null, onClick: () => setAsking({ how, runs }) };
  return html`
    <${Menu} label=${t('rerun')} icon="reload" items=${[row('failed', failed), row('all', every)]} />
    ${asking && html`<${Confirm} name=${`rerun-${asking.how}`} values=${{ repo, count: asking.runs.length }} onRun=${send} onClose=${() => setAsking(null)} />`}
  `;
}

/** 競合したファイル。手元の git で、取り込む前に確かめる（何も書き換えない） */
function Conflicts({ pull }) {
  const giving = useContext(Giving);
  const [files, setFiles] = useState([]);
  useEffect(() => {
    let live = true;
    void run('conflicts', pull.baseRefName, pull.headRefOid).then((said) => live && setFiles(said.split('\n').filter(Boolean)), () => {});
    return () => (live = false);
  }, [pull.headRefOid, pull.baseRefName]);
  return html`
    ${files.length > 0 && html`<ul class="conflicts">${files.map((file) => html`<li key=${file}><code>${file}</code></li>`)}</ul>`}
    ${giving && html`<p class="actions"><${Button} small label=${t('give-conflict')} onClick=${() => giving.conflict(files)} /></p>`}
  `;
}

/** マージ先から遅れているコミットの数 */
function Behind({ host, pull }) {
  const { said } = useLoad(() => 300, 'behind', host, pull.repository.nameWithOwner, pull.baseRefName, pull.headRefOid);
  const count = said?.data?.repository?.ref?.compare?.behindBy;
  return count > 0 && html`<p class="note">${t('behind-by', { count, base: pull.baseRefName })}</p>`;
}

/** マージできるか、できなければその理由。許可を待っている実行があれば、それも */
export function Standing({ host, pull, place, write }) {
  /** 許可する実行。開いたときに見せたものだけ */
  const [asking, setAsking] = useState(null);
  const merge = mergeOf(pull);
  const held = pull.state === 'OPEN' ? heldRuns(pull) : [];
  const repo = pull.repository.nameWithOwner;
  const approve = async () => {
    await write('rerun', { repo, how: 'approve', runs: asking });
    tell(t('done-rerun'));
  };
  return html`
    ${merge &&
    html`<div class=${`band ${merge.tone}`}>
      <p>${t(`merge-${merge.word}`, { base: pull.baseRefName })}</p>
      ${merge.word === 'conflict' && html`<${Conflicts} pull=${pull} />`}
      ${(pull.viewerCanUpdateBranch || merge.word === 'behind' || merge.word === 'conflict') && html`<${Behind} host=${host} pull=${pull} />`}
    </div>`}
    ${held.length > 0 && html`<div class="band warning"><p>${t('runs-held', { count: held.length })}</p>${canWrite(place) && html`<${Button} small label=${t('approve-runs')} onClick=${() => setAsking(held)} />`}</div>`}
    ${asking && html`<${Confirm} name="rerun-approve" values=${{ repo, count: asking.length }} onRun=${approve} onClose=${() => setAsking(null)} />`}
  `;
}
