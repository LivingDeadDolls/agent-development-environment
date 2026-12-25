import type { AppContext } from '../../app/context.ts';
import type { Found, Source } from '../../app/sources.ts';
import type { MessageCall } from '../../domain/messages.gen.ts';
import { textOf, type Shortcut } from '../../domain/shortcut.ts';
import type { Translate } from '../../domain/translate.ts';

/** 開いているタスクに対してするもの。開いていなければ、何も起きない */
const OF_TASK = /^(tab|pane|split|focus|find|task-(rename|pin|archive|up|down|remove))(-|$)/;

/** メニューにある操作と、会話と、プラグインのコマンド。名前とキーは、ショートカットの表（crates/app-core/src/shortcuts.rs）のもの。 */
export function operations({ format, workspace, settings, plugins, layouts, host }: AppContext): Source {
  const t = format as Translate;

  /** プラグインのコマンドとページ。画面のメニューと同じく、開いているタスクと、使っているタブで動くものだけ */
  async function ofPlugins(task: number, keys: Map<string, string | null>): Promise<Found[]> {
    const used = (await layouts.tabs()).find((tab) => tab.task === task && tab.used);
    const one = ({ plugin, command, title, icon, picks }: (typeof plugins.openers)[number], ...args: string[]): Found => {
      const image = icon ? { image: icon } : 'plug';
      const run = (...more: string[]) => {
        workspace.toTerminal();
        return plugins.port.run(plugin, command, task, [...args, ...more]);
      };
      const from = plugins.all.find(({ id }) => id === plugin)!.name;
      return {
        id: `${plugin}.${command}`,
        label: title,
        detail: title.includes(from) ? undefined : from,
        icon: image,
        keys: keys.get(`${plugin}.${command}`),
        run: () => run(),
        next: picks ? () => picks.map((pick) => ({ id: pick.value, label: pick.title || t('settings-none'), icon: pick.selected ? 'check' : image, run: () => run(pick.value) })) : undefined,
      };
    };
    const pages = plugins.pages.filter(({ menu }) => menu === 'tab-new');
    /** 開いて、そこに移る */
    const open = (kind: string) => async () => {
      workspace.toTerminal();
      const { groups, active } = await layouts.addGroup(task, { kind });
      await host.showTab(`${task}.${groups.find(({ id }) => id === active)!.focused}`);
    };
    return [
      ...(plugins.agents.length ? [{ id: 'chat', label: t('chat-new'), words: 'chat', icon: 'chat', run: open('chat') } satisfies Found] : []),
      ...plugins.openers.map((opener) => one(opener)),
      ...(used ? plugins.actionsOf(used.front.command).map((action) => one(action, `${task}.${used.pane.id}`)) : []),
      ...pages.map(({ kind, title, icon }): Found => ({ id: kind, label: title, icon: icon ? { image: icon } : 'plug', run: open(kind) })),
    ];
  }

  return {
    id: 'operation',
    title: () => t('palette-operations'),
    mark: '>',
    first: (all) => all,
    async load() {
      const { task } = workspace;
      const all = await settings.shortcuts();
      // 番号で選ぶものは、タブそのものを探せるので出さない
      const listed = all.filter(({ id }) => !id.includes('.') && id !== 'palette' && !/^tab-\d$/.test(id) && (task !== null || !OF_TASK.test(id)));
      // アプリのメニューのもの（設定、完全に終了）は、後ろに置く
      const ofApp = ({ group }: Shortcut) => typeof group !== 'string' && group.key === ('app-name' satisfies MessageCall[0]);
      // 「タスク」メニューの「名前を変更」のように、名前だけでは、何のことか分からないものがある
      const menu = (one: Shortcut) => (ofApp(one) ? undefined : textOf(format, one.group));
      const standard = [...listed.filter((one) => !ofApp(one)), ...listed.filter(ofApp)];
      return [
        // 名前は英語なので、画面の言語が何でも、英語で見つかる
        ...standard.map((one): Found => ({ id: one.id, label: textOf(format, one.title), detail: menu(one), words: one.id.replaceAll('-', ' '), icon: 'command', keys: one.keys, run: () => host.act(one.id) })),
        ...(task === null ? [] : await ofPlugins(task, new Map(all.map(({ id, keys }) => [id, keys])))),
      ];
    },
  };
}
