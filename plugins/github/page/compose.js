// 今いるブランチから PR を作る画面。書きかけは、アプリを閉じても残る。エージェントが CLI で渡した下書きも、ここに出す
import { useEffect, useRef, useState } from './vendor/hooks.js';
import { html, keep, kept, load, run, t } from './base.js';
import { Area, Button } from './parts.js';
import { closing, firstWords } from './pull.js';

const read = (name) => kept(name).catch(() => null);

/** 作れたら onMade。here は load.pl の side が返すもの（place は、下書きの名前） */
export function Compose({ here, place, reload, onMade }) {
  const { work } = here;
  const [own, handed] = [`draft-${here.place}`, `handed-${here.place}`];
  /** 画面に出しているもの。{ title, body, base, draft, at } */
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
  /** 文を書いてもらえるプラグイン */
  const [writers, setWriters] = useState([]);
  const [writing, setWriting] = useState(false);

  useEffect(() => {
    let live = true;
    void (async () => {
      const asked = load(3600, 'compose', here.host, here.repo).then(({ said }) => said?.data?.repository ?? {});
      void asked.then((found) => live && setOptions(found));
      void load(600, 'writers').then(({ said }) => live && setWriters(said ?? []));
      const [mine, given] = await Promise.all([read(own), read(handed)]);
      typed.current = !!mine;
      seen.current = given?.at ?? 0;
      // 書いたものも、渡されたものも無ければ、コミットとひな形から
      const first = mine ?? { base: '', draft: here.draft, ...(given ?? firstWords(here, (await asked).pullRequestTemplates?.[0]?.body)) };
      if (!live) return;
      show(first);
      if (mine && given?.at > mine.at) setOther(given);
    })();
    // エージェントが下書きを渡すのを待つ。ファイルを 1 つ読むだけで、GitHub には聞かない
    const timer = setInterval(async () => {
      if (!now.current || !(await plugin.visible())) return;
      const given = await read(handed);
      if (!live || !(given?.at > seen.current)) return;
      seen.current = given.at;
      if (typed.current) return setOther(given);
      // マージ先などは、書いてあるときだけ替わる
      show({ ...now.current, ...given });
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

  if (!draft) return html`<p class="note">${t('loading')}</p>`;
  const natural = work.base || place.defaultBranchRef?.name || '';
  const base = draft.base || natural;
  const [owner] = here.from.split('/');
  const inside = here.from.toLowerCase() === here.repo.toLowerCase();
  const same = inside && here.head === base;
  // マージ先を自分で決めていれば、理由を出したうえで、直せるように残す
  const stop = !here.branch ? 'no-branch' : draft.base ? null : same ? 'on-base' : work.count === 0 ? 'no-commits' : null;
  if (stop) return html`<p class="note">${t(`stop-${stop}`, { base })}</p>`;

  const create = async () => {
    setBusy(true);
    setError('');
    try {
      const { title, body, draft: asDraft } = now.current;
      await run('write', JSON.stringify({ act: 'create', host: here.host, repo: here.repo, from: here.from, to: here.to, id: place.id, head: here.head, base, oid: work.oid, title: title.trim(), body, draft: !!asDraft }));
      onMade();
    } catch (e) {
      setError(e.message);
    }
    // 作れなかったのは、手元かリモートが変わったためのことが多い。どちらでも、今の様子を出す
    await reload();
    setBusy(false);
  };
  /** 書いてもらう。書いたものは、エージェントの下書きとして届く（上の、待っている所で出る）。書いているものがあれば、どちらを使うかを選べる */
  const ask = async () => {
    setWriting(true);
    setError('');
    await run('words', base, options?.pullRequestTemplates?.[0]?.body ?? '').catch((e) => setError(e.message));
    setWriting(false);
  };
  const branches = (options?.refs?.nodes ?? []).map(({ name }) => name).filter((name) => !inside || name !== here.head);
  const under = options?.refs?.nodes?.find(({ name }) => name === base)?.associatedPullRequests?.nodes?.[0];
  // 1 度も送っていなければ null。送り先のほうが先に進んでいれば 0
  const pushes = work.unsent !== 0;
  const count = work.unsent ?? (base === natural ? work.count : null);
  // form にしない。題の欄で Enter を押しただけで、公開してしまう
  return html`
    <div class="compose">
      ${other && html`<div class="band"><p>${t('draft-other')}</p><${Button} small label=${t('draft-use')} disabled=${busy} onClick=${() => (setOther(null), change(other))} /><${Button} small label=${t('draft-ignore')} disabled=${busy} onClick=${() => setOther(null)} /></div>`}
      ${writers.length > 0 && html`<div class="row"><span class="grow"></span><${Button} small label=${writing ? t('words-writing') : t('words-ask')} title=${t('words-detail', { name: writers.join('・') })} disabled=${busy || writing} onClick=${ask} /></div>`}
      <label>${t('pull-title')}<input value=${draft.title} onInput=${(event) => change({ title: event.currentTarget.value })} disabled=${busy} autocomplete="off" spellcheck=${false} /></label>
      <label>${t('pull-body')}<${Area} value=${draft.body} onInput=${(body) => change({ body })} disabled=${busy} rows="6" /></label>
      ${closing(here, draft.body) !== draft.body.trimEnd() && html`<div class="row"><p class="note grow">${t('closing-left')}</p><${Button} small label=${t('closing-add')} disabled=${busy} onClick=${() => change({ body: closing(here, now.current.body) })} /></div>`}
      <label>${t('pull-base')}<input value=${base} list="branches" onChange=${(event) => change({ base: event.currentTarget.value.trim() })} disabled=${busy} autocomplete="off" spellcheck=${false} /></label>
      <datalist id="branches">${branches.map((name) => html`<option value=${name} />`)}</datalist>
      ${under && html`<p class="note">${t('stacks-on', { number: under.number, title: under.title })}</p>`}
      <label class="check"><input type="checkbox" checked=${!!draft.draft} onChange=${(event) => change({ draft: event.currentTarget.checked })} disabled=${busy} />${t('as-draft')}</label>
      ${work.behind > 0 && html`<p class="note warning">${t('sent-elsewhere', { count: work.behind })}</p>`}
      ${work.changed > 0 && html`<p class="note warning">${t('uncommitted', { count: work.changed })}</p>`}
      ${same
        ? html`<p class="note warning">${t('problem-same-branch')}</p>`
        : html`<p class="note">${t('will-create', { repo: here.repo, head: inside ? here.head : `${owner}:${here.head}`, base })}${pushes && html`<br />${count === null ? t('will-push-some', { remote: here.to, repo: here.from }) : t('will-push', { count, remote: here.to, repo: here.from })}`}</p>`}
      ${error && html`<p class="error" role="alert">${error}</p>`}
      <${Button} primary label=${busy ? t('creating') : pushes ? t('push-and-create') : t('create-pull')} disabled=${busy || swapped || same || !draft.title.trim() || !base} onClick=${create} />
    </div>
  `;
}
