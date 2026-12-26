import { getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
import type { Tabs } from '../../app/tabs.svelte.ts';
import { toMessage } from '../../app/to-message.ts';
import type { MenuItem } from '../../components/MenuList.svelte';
import type { Content, Side } from '../../domain/layout.ts';

type Command = ReturnType<typeof getPlugins>['openers'][number];

/** タブを開くメニューの中身。部品を作るときに呼ぶ。 */
export function createOpening(tabs: () => Tabs) {
  const t = getTranslate();
  const plugins = getPlugins();
  const workspace = getWorkspace();

  /** beside があれば、開くタブは、そこを分けたものになる */
  function run(task: number, plugin: string, command: string, args: string[] = [], beside?: string) {
    // 開いたタブは外からの変更として届くので、検索欄に残っていると、続きがそこに入る（TabArea の reload）
    workspace.toTerminal();
    void plugins.port.run(plugin, command, task, args, beside).catch((e) => (workspace.error = toMessage(e)));
  }
  const face = (icon: string | null): MenuItem['icon'] => (icon ? { image: icon } : 'plug');
  const commands = (task: number, all: Command[], args: string[] = [], beside?: string): MenuItem[] =>
    all.map(({ plugin, command, title, icon, picks }) => ({
      label: title,
      icon: face(icon),
      onclick: () => run(task, plugin, command, args, beside),
      submenu: picks?.map((pick) => ({ label: pick.title || t('settings-none'), badge: pick.label, meter: pick.meter && { ...pick.meter, label: t('meter-label', { title: pick.meter.title, text: pick.meter.text }) }, selected: pick.selected, onclick: () => run(task, plugin, command, [...args, pick.value], beside) })),
    }));

  /** ターミナルのほかに開けるもの。プラグインごとに 1 行で、1 つ目のコマンドが行そのもの、残りは、右端の「›」で横に開く */
  const others = (task: number, open: (content: Content) => unknown, beside?: string): MenuItem[] => [
    { label: t('browser-title'), icon: 'globe', onclick: () => void open({ kind: 'browser' }) },
    ...[...new Set(plugins.openers.map(({ plugin }) => plugin))].flatMap((id): MenuItem[] => {
      const all = commands(task, plugins.openers.filter(({ plugin }) => plugin === id), [], beside);
      const [first, ...rest] = all;
      // 1 つ目が選ばせるものだと、行を押して動かせないので、まとめない
      if (!first || !rest.length || first.submenu) return all;
      return [{ ...first, more: { label: t('tab-new-more', { name: first.label }), items: rest.map((item) => ({ ...item, icon: undefined })) } }];
    }),
    ...plugins.pages.filter(({ menu }) => menu === 'tab-new').map(({ kind, title, icon }): MenuItem => ({ label: title, icon: face(icon), onclick: () => void open({ kind }) })),
  ];

  /** ペインを分けて開くもの。並んでいるものは右に、ほかの側は、下の行から選ぶ */
  function splits(task: number, pane: number): MenuItem[] {
    const to = (side: Side): MenuItem[] => [
      { label: t('settings-page-terminal'), icon: 'terminal', onclick: () => void tabs().split(pane, side) },
      ...others(task, (content) => tabs().split(pane, side, content), `${task}.${pane} ${side}`),
    ];
    return [
      ...to('right'),
      { label: t('split-left'), icon: 'panel-left', lined: true, submenu: to('left') },
      { label: t('split-down'), icon: 'panel-down', submenu: to('down') },
      { label: t('split-up'), icon: 'panel-up', submenu: to('up') },
    ];
  }

  /** 選べるものと今の値（アカウントなど）を聞き直す */
  const ask = (task: number) => void plugins.askPicks(workspace.board.tasks.find(({ id }) => id === task)?.project ?? null);

  return { ask, run, commands, splits, news: (task: number) => others(task, (content) => tabs().add(content)) };
}
