// 今いるブランチから PR を作る欄（「Draft PR」か「PR」を押すと開く）。書きかけは、アプリを閉じても残る。エージェントが CLI で渡した下書きも、ここに出す
import { useEffect, useRef, useState } from './vendor/hooks.js';
import { html, keep, load, run, t } from './base.js';
import { Area, Button, Loading } from './parts.js';
import { firstWords } from './pull.js';

/** 覚えたもの（keep.pl）。無ければ null */
export const readKept = async (name) => JSON.parse((await run('keep', name).catch(() => '')) || 'null');

/** asDraft なら、下書きの PR にする。作れたら onClose。here は load.pl の side が返すもの（place は、下書きの名前） */
export function Compose({ asDraft, here, place, reload, onClose }) {
  const { work } = here;
  const [own, handed] = [`draft-${here.place}`, `handed-${here.place}`];
  /** 画面に出しているもの。{ title, body, base, at } */
  const [draft, setDraft] = useState(null);
  const now = useRef(null);
  const show = (next) => {
    now.current = next;
    setDraft(next);
  };
  const [options, setOptions] = useState(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  /** 利用者が書いた後に、エージェントが渡した下書き */
  const [other, setOther] = useState(null);
  /** 中身が替わったばかり。読んでいないものを送らないように、少しの間は押せない */
  const [swapped, setSwapped] = useState(false);
  const typed = useRef(false);
  const seen = useRef(0);

  useEffect(() => {
    let live = true;
    void (async () => {
      const asked = load(3600, 'compose', here.host, here.repo).then(({ said }) => said?.data?.repository ?? {});
      void asked.then((found) => live && setOptions(found));
      const [mine, given] = await Promise.all([readKept(own), readKept(handed)]);
      typed.current = !!mine;
      seen.current = given?.at ?? 0;
      // 書いたものも、渡されたものも無ければ、コミットとひな形から
      const first = mine ?? given ?? { ...firstWords(here, (await asked).pullRequestTemplates?.[0]?.body), base: '' };
      if (!live) return;
      show(first);
      if (mine && given?.at > mine.at) setOther(given);
    })();
    // エージェントが下書きを渡すのを待つ。ファイルを 1 つ読むだけで、GitHub には聞かない
    const timer = setInterval(async () => {
      if (!now.current || !(await plugin.visible())) return;
      const given = await readKept(handed);
      if (!live || !(given?.at > seen.current)) return;
      seen.current = given.at;
      if (typed.current) return setOther(given);
      show(given);
      setSwapped(true);
      setTimeout(() => live && setSwapped(false), 1500);
    }, 3000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [here.place]);

  const change = (more) => {
    typed.current = true;
    show({ ...now.current, ...more, at: Date.now() / 1000 });
    void keep(own, now.current).catch((e) => setError(e.message));
  };

  if (!draft) return html`<${Loading} />`;
  const natural = work.base || place.defaultBranchRef?.name || '';
  const base = draft.base || natural;
  const [owner] = here.from.split('/');
  const inside = here.from.toLowerCase() === here.repo.toLowerCase();
  const same = inside && here.head === base;
  // マージ先を自分で決めていれば、理由を出したうえで、直せるように残す
  const stop = !here.branch ? 'no-branch' : draft.base ? null : same ? 'on-base' : work.count === 0 ? 'no-commits' : null;
  const cancel = html`<${Button} label=${t('cancel')} disabled=${busy} onClick=${onClose} />`;
  if (stop) return html`<div class="compose card"><p class="note">${t(`stop-${stop}`, { base })}</p><footer>${cancel}</footer></div>`;

  const create = async () => {
    setBusy(true);
    setError('');
    try {
      const { title, body } = now.current;
      await run('write', JSON.stringify({ act: 'create', host: here.host, repo: here.repo, from: here.from, to: here.to, id: place.id, head: here.head, base, oid: work.oid, title: title.trim(), body, draft: asDraft }));
      onClose();
    } catch (e) {
      setError(e.message);
    }
    // 作れなかったのは、手元かリモートが変わったためのことが多い。どちらでも、今の様子を出す
    await reload();
    setBusy(false);
  };
  const branches = (options?.refs?.nodes ?? []).map(({ name }) => name).filter((name) => !inside || name !== here.head);
  const under = options?.refs?.nodes?.find(({ name }) => name === base)?.associatedPullRequests?.nodes?.[0];
  // 1 度も送っていなければ null。送り先のほうが先に進んでいれば 0
  const pushes = work.unsent !== 0;
  const count = work.unsent ?? (base === natural ? work.count : null);
  const goes = { repo: here.repo, head: inside ? here.head : `${owner}:${here.head}`, base };
  // form にしない。題の欄で Enter を押しただけで、公開してしまう
  return html`
    <div class="compose card">
      ${other && html`<div class="band"><p>${t('draft-other')}</p><${Button} small label=${t('draft-use')} disabled=${busy} onClick=${() => (setOther(null), change(other))} /><${Button} small label=${t('draft-ignore')} disabled=${busy} onClick=${() => setOther(null)} /></div>`}
      <label>${t('pull-title')}<input value=${draft.title} onInput=${(event) => change({ title: event.currentTarget.value })} disabled=${busy} autocomplete="off" spellcheck=${false} /></label>
      <label>${t('pull-body')}<${Area} value=${draft.body} onInput=${(body) => change({ body })} disabled=${busy} rows="6" /></label>
      <label>${t('pull-base')}<input value=${base} list="branches" onChange=${(event) => change({ base: event.currentTarget.value.trim() })} disabled=${busy} autocomplete="off" spellcheck=${false} /></label>
      <datalist id="branches">${branches.map((name) => html`<option value=${name} />`)}</datalist>
      ${under && html`<p class="note">${t('stacks-on', { number: under.number, title: under.title })}</p>`}
      ${work.behind > 0 && html`<p class="note warning">${t('sent-elsewhere', { count: work.behind })}</p>`}
      ${work.tree.changed > 0 && html`<p class="note warning">${t('uncommitted', { count: work.tree.changed })}</p>`}
      ${same
        ? html`<p class="note warning">${t('problem-same-branch')}</p>`
        : html`<p class="note">${asDraft ? t('will-create-draft', goes) : t('will-create', goes)}${pushes && html`<br />${count === null ? t('will-push-some', { remote: here.to, repo: here.from }) : t('will-push', { count, remote: here.to, repo: here.from })}`}</p>`}
      ${error && html`<p class="error" role="alert">${error}</p>`}
      <footer>${cancel}<${Button} busy=${busy} primary label=${busy ? t('creating') : asDraft ? t('create-draft') : t('create-pull')} disabled=${busy || swapped || same || !draft.title.trim() || !base} onClick=${create} /></footer>
    </div>
  `;
}
