import type { MenuItem } from '../components/MenuList.svelte';
import type { Translate } from '../domain/translate.ts';
import type { Opener } from './plugins.svelte.ts';

/** プラグインのコマンドを、メニューの行にする。横の一覧から選んだ値は、run の最後に付く。 */
export const pluginItems = (t: Translate, commands: Opener[], run: (plugin: string, command: string, ...picked: string[]) => void): MenuItem[] =>
  commands.map(({ plugin, command, title, icon, picks }) => ({
    label: title,
    icon: icon ? { image: icon } : 'plug',
    onclick: () => run(plugin, command),
    submenu: picks?.map(({ value, title, selected }) => ({ label: title || t('settings-none'), selected, onclick: () => run(plugin, command, value) })),
  }));
