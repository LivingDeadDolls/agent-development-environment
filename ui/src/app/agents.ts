import { labelOf, panesOf, type Label } from '../domain/layout.ts';
import type { Translate } from '../domain/translate.ts';
import type { LayoutPort } from '../ports/layout.ts';
import { terminalTitle } from './terminal-title.ts';

/** タスクで動いているエージェントか、会話 1 つ */
export interface Agent {
  /** タブの名前（1.2 の形） */
  tab: string;
  /** 画面に出す名前 */
  name: string;
  /** 動いているコマンド。会話なら null */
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
  return panes.flatMap(({ id, kind }, i): Agent[] => {
    const label = labelOf(labels[i]!, labels);
    if (kind === 'chat') return [{ tab: `${task}.${id}`, name: label.title ? terminalTitle(t, label) : t('tab-chat', { number: label.number }), command: null }];
    return isAgent(label.command) ? [{ tab: `${task}.${id}`, name: terminalTitle(t, label), command: label.command }] : [];
  });
}
