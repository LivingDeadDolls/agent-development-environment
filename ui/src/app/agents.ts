import type { MenuItem } from '../components/MenuList.svelte';
import { labelOf, panesOf, type Label } from '../domain/layout.ts';
import type { Recipient } from '../domain/review.ts';
import type { Translate } from '../domain/translate.ts';
import type { LayoutPort } from '../ports/layout.ts';
import type { Plugins } from './plugins.svelte.ts';
import { terminalTitle } from './terminal-title.ts';

/** タスクで動いているエージェント 1 つ */
export interface Agent {
  /** タブの名前（1.2 の形） */
  tab: string;
  /** 画面に出す名前 */
  name: string;
  /** 動いているコマンド */
  command: string | null;
}

/** 指示を渡せるもの。並びの順。isAgent は、そのコマンドがエージェントかを答えるもの。 */
export async function agentsIn(task: number, layouts: LayoutPort, isAgent: (command: string | null) => boolean, t: Translate): Promise<Agent[]> {
  const panes = (await layouts.layout(task)).groups.flatMap(panesOf);
  const fronts = await layouts.paneFronts(
    task,
    panes.map(({ id }) => id),
    [],
  );
  const labels = panes.map(({ number }, i): Label => ({ number, command: fronts[i]?.command ?? null, title: fronts[i]?.title ?? null }));
  return panes.flatMap(({ id }, i): Agent[] => {
    const label = labelOf(labels[i]!, labels);
    return isAgent(label.command) ? [{ tab: `${task}.${id}`, name: terminalTitle(t, label), command: label.command }] : [];
  });
}

/** 指示を渡す相手を選ぶメニュー。動いているもの（agentsIn の返したもの）、新しく始めるものの順。 */
export function recipients(agents: Agent[], plugins: Plugins, t: Translate, send: (to: Recipient) => void): MenuItem[] {
  const face = (icon: string | null): MenuItem['icon'] => (icon ? { image: icon } : 'plug');
  return [
    ...agents.map(({ tab, name, command }): MenuItem => ({ label: t('note-send', { name }), icon: face(plugins.iconOf(command)), onclick: () => send({ tab }) })),
    ...plugins.starters.map(({ plugin, title, icon }): MenuItem => ({ label: t('note-send-new', { name: title }), icon: face(icon), onclick: () => send({ agent: plugin }) })),
  ];
}
