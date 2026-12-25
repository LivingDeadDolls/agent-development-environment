// PR のコード。差分を読み、行にコメントする。コメントは手元にためて、レビューと一緒に送る（すぐに送ることもできる）
import { useEffect, useMemo, useRef, useState } from './vendor/hooks.js';
import { lightly, tell, useRows, writer } from './act.js';
import { browse, html, number, t, useLoad } from './base.js';
import { breakdown, follow, markOf, rowsOf } from './diff.js';
import { Draft, File, letterOf } from './file.js';
import { Button, Menu, Problem } from './parts.js';
import { Submit } from './review.js';

/** これより多く変わったファイルと、全部でこれを超えた後のファイルは、たたんでおく（行） */
const [LONG, WHOLE] = [400, 4000];

/** reload は、PR を読み直すもの */
export function Code({ host, pull, viewer, write, reload: again, onLink, look, onLook }) {
  const repo = pull.repository.nameWithOwner;
  const place = { host, repo, number: pull.number, id: pull.id };
  /** 見ているコミット。書いている間に新しいコミットが届いても、行がずれないように、替えるのは利用者が選んだとき */
  const [oid, setOid] = useState(pull.headRefOid);
  /** 見ている差分。ためたコメントの行は、この差分のもの */
  const version = `${oid} ${pull.baseRefName}`;
  // 決まったコミットの差分は、もう変わらない
  const { said, problem, reload } = useLoad(86400, 'files', host, repo, pull.number, oid, pull.baseRefName);
  const views = useLoad(() => 600, 'viewed', host, repo, pull.number);
  const name = `review-${pull.id}`;
  /** 手元にためた、まだ送っていないコメント。PR ごとに覚える */
  const [drafts, setDraft, ready] = useRows(name);
  const [at, setAt] = useState(null);
  const [typed, setTyped] = useState('');
  const [folds, setFolds] = useState({});
  const [sending, setSending] = useState(false);
  const [busy, setBusy] = useState(false);
  const pane = useRef(null);
  const files = useMemo(() => said?.flat() ?? [], [said]);
  const rowsIn = (path) => rowsOf(files.find(({ filename }) => filename === path)?.patch);
  const fresh = oid === pull.headRefOid;
  // 読んでいる間に push されていたら（moved-head）、このコミットの差分は、もう読めない
  const moved = problem?.kind === 'moved-head';
  useEffect(() => void (moved && again()), [problem]);
  // 書きかけが無ければ、新しいコミットに付いていく
  useEffect(() => {
    if (!fresh && ready && ((!at && !drafts.length && !sending) || (moved && !said))) setOid(pull.headRefOid);
  }, [pull.headRefOid, ready, at, drafts.length, sending, moved, said]);
  // 前の差分で書いたコメントは、今の差分の行に合わせる。どの行か決まらないものは、利用者が確かめるまで送らない
  useEffect(() => {
    if (!said || !ready) return;
    for (const one of drafts) if (one.version !== version) setDraft(one.id, { ...follow(one, rowsIn(one.path)), version });
    if (at && at.version !== version) {
      const next = follow(at, rowsIn(at.path));
      setAt({ ...next, version, ...(next.lost && { line: null, start: null, lost: false }) });
    }
  }, [said, version, ready, drafts, at]);
  if (!said) return problem && !moved ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;

  const viewed = Object.fromEntries((views.said ?? []).map(({ path, viewerViewedState }) => [path, viewerViewedState]));
  const shown = files.filter(({ filename }) => filename.toLowerCase().includes(typed.toLowerCase()));
  // 初めから全部を開くと、大きな PR で画面が重くなる
  let total = 0;
  const short = new Set(files.filter(({ filename, changes }) => viewed[filename] !== 'VIEWED' && changes <= LONG && (total += changes) <= WHOLE).map(({ filename }) => filename));
  const isOpen = ({ filename }) => folds[filename] ?? short.has(filename);
  const threads = pull.reviewThreads.nodes;
  const inFiles = ({ path }) => files.some(({ filename }) => filename === path);
  // 送れるのは、今の差分のどこに付くかが、画面に見えているものだけ
  const sendable = drafts.filter((one) => inFiles(one) && !one.lost && one.version === version && (!one.line || markOf(rowsIn(one.path), one)));
  const gone = (ids) => ids.forEach((id) => setDraft(id, null));
  const acts = {
    /** 1 つだけ、すぐに送る */
    onSend: async (one) => {
      setBusy(true);
      await lightly(write('review', { id: pull.id, oid, event: 'COMMENT', body: '', threads: [one], sent: { [name]: [one.id] } }).then(() => (gone([one.id]), tell(t('sent')))));
      setBusy(false);
    },
    onWhole: (one) => setDraft(one.id, { ...one, line: null, start: null, lost: false }),
    onRemove: ({ id }) => gone([id]),
  };
  const jump = (path) => {
    setFolds({ ...folds, [path]: true });
    requestAnimationFrame(() => pane.current.querySelector(`[data-path="${CSS.escape(path)}"]`)?.scrollIntoView({ block: 'start' }));
  };
  const every = (open) => setFolds(Object.fromEntries(files.map(({ filename }) => [filename, open])));
  return html`
    <div class="code-tab" ref=${pane}>
      <div class="bar code-bar">
        <input type="search" value=${typed} placeholder=${t('filter-files')} aria-label=${t('filter-files')} onInput=${(event) => setTyped(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />
        ${views.said && html`<span class="muted">${t('viewed-count', { done: files.filter(({ filename }) => viewed[filename] === 'VIEWED').length, count: files.length })}</span>`}
        <span class="grow"></span>
        <${Menu} label=${t('code-look')} items=${[{ label: t('side-by-side'), selected: !!look.split, onClick: () => onLook({ ...look, split: !look.split }) }, !look.split && { label: t('wrap-lines'), selected: !!look.wrap, onClick: () => onLook({ ...look, wrap: !look.wrap }) }, { label: t('fold-all'), lined: true, onClick: () => every(false) }, { label: t('unfold-all'), onClick: () => every(true) }]} />
        ${pull.state === 'OPEN' && html`<${Button} primary label=${sendable.length ? t('send-review-with', { count: sendable.length }) : t('send-review')} onClick=${() => setSending(true)} />`}
      </div>
      <p class="muted breakdown">${breakdown(files).map(({ sort, additions, deletions, files: count }) => html`<span key=${sort} title=${t('changed-files', { count })}>${t(`sort-of-${sort}`)} <span class="plus">+${number(additions)}</span> <span class="minus">−${number(deletions)}</span></span>`)}</p>
      ${problem && !moved && html`<${Problem} problem=${problem} onRetry=${reload} />`}
      ${!fresh && html`<div class="band warning"><p>${t('new-commits')}</p><${Button} small label=${t('show-new')} onClick=${() => setOid(pull.headRefOid)} /></div>`}
      ${pull.reviews?.totalCount > 0 && html`<div class="band"><p>${t('pending-elsewhere')}</p><${Button} small icon="link" label=${t('open-in-browser')} onClick=${() => void browse(`${pull.url}/files`)} /></div>`}
      ${pull.reviewThreads.totalCount > threads.length && html`<p class="note">${t('threads-cut', { count: pull.reviewThreads.totalCount })}</p>`}
      ${drafts.filter((one) => !inFiles(one)).map((draft) => html`<${Draft} key=${draft.id} draft=${draft} busy=${busy} acts=${{ onRemove: acts.onRemove }} note=${t('file-gone', { path: draft.path })} />`)}
      <div class="code-body">
        <nav class="files" aria-label=${t('files')}>
          <ul>${shown.map((file) => html`<li key=${file.filename}><button type="button" tabindex="0" class=${`plain ${viewed[file.filename] === 'VIEWED' ? 'muted' : ''}`} title=${file.filename} onClick=${() => jump(file.filename)}><span class=${`letter ${letterOf(file)}`} aria-hidden="true">${letterOf(file)}</span><span class="name">${file.filename.split('/').at(-1)}<small>${file.filename.split('/').slice(0, -1).join('/')}</small></span></button></li>`)}</ul>
        </nav>
        <div class="diffs">
          ${shown.map(
            (file) => html`
              <${File}
                key=${file.filename}
                file=${file}
                place=${place}
                oid=${oid}
                fresh=${fresh}
                viewed=${viewed[file.filename]}
                onViewed=${(path, on) => writer(place, views.reload)('viewed', { id: pull.id, path, on })}
                look=${look}
                threads=${threads.filter(({ path }) => path === file.filename)}
                drafts=${drafts.filter(({ path }) => path === file.filename)}
                at=${at?.path === file.filename ? at : null}
                onAt=${(spot) => setAt(spot && { ...spot, path: file.filename, version })}
                write=${write}
                onDraft=${(one) => ((id) => setDraft(id, { ...one, id }))(`${Date.now()}`)}
                acts=${acts}
                writing=${`line-${pull.id}`}
                onLink=${onLink}
                open=${isOpen(file)}
                onOpen=${(open) => setFolds((before) => ({ ...before, [file.filename]: open }))}
                busy=${busy}
              />
            `,
          )}
          ${!shown.length && html`<p class="empty">${t('no-files')}</p>`}
          ${files.length >= 3000 && html`<p class="note">${t('files-cut')}</p>`}
        </div>
      </div>
      ${sending && html`<${Submit} pull=${pull} place=${place} oid=${oid} fresh=${fresh} own=${viewer === pull.author?.login} drafts=${sendable} name=${name} write=${write} onSent=${gone} onClose=${() => setSending(false)} />`}
    </div>
  `;
}
