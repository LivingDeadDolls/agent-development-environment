import type { MenuItem } from '../components/MenuList.svelte';
import { labelOf, panesOf, tabName, type Label } from '../domain/layout.ts';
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

/** 指示を渡せるもの。並びの順。agentName は、そのコマンドがエージェントなら、その名前を返すもの。link は、タスクに紐付けたものの番号。 */
export async function agentsIn(task: number, layouts: LayoutPort, agentName: Plugins['agentName'], link: string, t: Translate): Promise<Agent[]> {
  const panes = (await layouts.layout(task)).groups.flatMap(panesOf);
  const fronts = await layouts.paneFronts(
    task,
    panes.map(({ id }) => id),
    [],
  );
  const labels = panes.map(({ number, title }, i): Label => {
    const command = fronts[i]?.command ?? null;
    return { number, command, title: tabName(title, fronts[i], link, agentName(command)) };
  });
  return panes.flatMap(({ id }, i): Agent[] => {
    const label = labelOf(labels[i]!, labels);
    return agentName(label.command) !== null ? [{ tab: `${task}.${id}`, name: terminalTitle(t, label), command: label.command }] : [];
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
