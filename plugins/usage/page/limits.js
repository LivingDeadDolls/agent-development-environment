// プランの上限。調べて言葉にするのは limits.pl で、ここは並べるだけ
import { make, meter, t } from './parts.js';

const row = ({ title, value, ratio, mark, tone, detail, pace }) =>
  make('div', { className: `window ${tone}`, title: detail }, make('span', {}, title), meter(ratio, mark), make('span', { className: 'value' }, value), pace && make('span', { className: 'pace' }, pace));

/** アカウント 1 つ。use は、そのアカウントに替える */
export const account = ({ service, name, account, folder, active, at, rows, note }, use) =>
  make(
    'li',
    { className: 'account' },
    make(
      'div',
      { className: 'head' },
      make('h3', {}, name),
      account ? make('span', { className: 'name' }, account) : null,
      active ? make('span', { className: 'active' }, t('active')) : null,
      make('span', { className: 'at' }, at ? t('checked', { time: at }) : ''),
      active ? null : make('button', { type: 'button', onclick: () => use(service, folder) }, t('use')),
    ),
    ...rows.map(row),
    note && make('p', { className: 'note' }, note),
  );
