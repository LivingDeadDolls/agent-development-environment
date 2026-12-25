// ラベル・担当・レビューを頼む人を、一覧から探して選ぶ
import { useEffect, useState } from './vendor/hooks.js';
import { html, t, useLoad } from './base.js';
import { Dialog, Problem } from './parts.js';

/** GitHub の色（6 桁の 16 進）だけを、CSS に入れる */
export const labelColor = (color) => `--label: #${/^[0-9a-f]{6}$/i.test(color) ? color : '888888'}`;

/** 今付いているもの。[{ id, name, detail, color, team }] */
export const currentOf = {
  labels: ({ labels }) => labels.nodes.map(({ id, name, color }) => ({ id, name, color })),
  assignees: ({ assignees }) => assignees.nodes.map(({ id, login }) => ({ id, name: login })),
  reviewers: ({ reviewRequests }) => reviewRequests.nodes.flatMap(({ requestedReviewer: who }) => (who ? [{ id: who.id, name: who.login ?? who.slug, team: who.__typename === 'Team' }] : [])),
};
/** 選べるもの。load.pl の choices の返事から */
export function choicesOf(kind, { repository, organization }) {
  if (kind === 'labels') return repository.labels.nodes.map(({ id, name, color, description }) => ({ id, name, color, detail: description }));
  const people = repository.assignableUsers.nodes.map(({ id, login, name }) => ({ id, name: login, detail: name }));
  if (kind !== 'reviewers') return people;
  return [...(organization?.teams?.nodes ?? []).map(({ id, slug, name }) => ({ id, name: slug, detail: name, team: true })), ...people];
}

/** 探して選ぶ一覧。chosen は選んだもの（id → 行）。omit は、出さない名前 */
export function Pick({ kind, place, chosen, onChange, omit }) {
  const [typed, setTyped] = useState('');
  const [words, setWords] = useState('');
  useEffect(() => {
    const timer = setTimeout(() => setWords(typed.trim()), 250);
    return () => clearTimeout(timer);
  }, [typed]);
  const { said, problem, reload } = useLoad(() => 600, 'choices', place.host, place.repo, kind, words);
  const found = said?.data ? choicesOf(kind, said.data).filter(({ name }) => name !== omit) : [];
  // 選んであるものは、探した言葉に合わなくても、上に残す
  const rows = [...[...chosen.values()].filter(({ id }) => !found.some((row) => row.id === id)), ...found];
  const press = (row) => {
    const next = new Map(chosen);
    if (!next.delete(row.id)) next.set(row.id, row);
    onChange(next);
  };
  return html`
    <div class="pick">
      <input type="search" value=${typed} placeholder=${t(`find-${kind}`)} aria-label=${t(`find-${kind}`)} onInput=${(event) => setTyped(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />
      <ul>
        ${rows.map((row) => html`<li key=${row.id}><label class="check"><input type="checkbox" checked=${chosen.has(row.id)} onChange=${() => press(row)} />${row.color ? html`<span class="label" style=${labelColor(row.color)}>${row.name}</span>` : html`<span>${row.name}</span>`}<span class="muted">${row.detail}</span></label></li>`)}
      </ul>
      ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
      ${!said && !problem && html`<p class="note">${t('loading')}</p>`}
      ${said && !rows.length && html`<p class="note">${t('list-none')}</p>`}
    </div>
  `;
}

/** 選んで、変える画面。kind は labels・assignees・reviewers。足したものと外したものだけを送る */
export function Choose({ kind, one, place, write, onClose }) {
  const [before] = useState(() => new Map(currentOf[kind](one).map((row) => [row.id, row])));
  const [chosen, setChosen] = useState(before);
  const add = [...chosen.values()].filter(({ id }) => !before.has(id));
  const drop = [...before.values()].filter(({ id }) => !chosen.has(id));
  const names = (rows) => rows.map(({ name }) => name).join('、');
  const send = () => write('set', { kind, id: one.id, number: one.number, add, drop });
  return html`
    <${Dialog} title=${t(`choose-${kind}`, { number: one.number })} submit=${t('save')} disabled=${!add.length && !drop.length} run=${send} onClose=${onClose}>
      <${Pick} kind=${kind} place=${place} chosen=${chosen} onChange=${setChosen} omit=${kind === 'reviewers' ? one.author?.login : null} />
      <p class="note">
        ${t('will-change', { repo: place.repo, number: one.number })}
        ${add.length > 0 && html`<br />${t('will-add', { names: names(add) })}`}${drop.length > 0 && html`<br />${t('will-drop', { names: names(drop) })}`}
      </p>
    <//>
  `;
}

/** 開くと、選んで変えるメニューの行。{ items, dialog }。許されていないものは出さない */
export function useChoices({ one, place, write, reviewers }) {
  const [asking, setAsking] = useState(null);
  const kinds = [reviewers && one.state === 'OPEN' && 'reviewers', one.viewerCanLabel && 'labels', one.viewerCanAssign && 'assignees'].filter(Boolean);
  const icons = { reviewers: 'eye', labels: 'label', assignees: 'person' };
  return {
    items: kinds.map((kind, i) => ({ label: t(`change-${kind}`), icon: icons[kind], lined: i === 0, onClick: () => setAsking(kind) })),
    dialog: asking && html`<${Choose} kind=${asking} one=${one} place=${place} write=${write} onClose=${() => setAsking(null)} />`,
  };
}
