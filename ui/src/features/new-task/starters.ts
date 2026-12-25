import type { Plugins } from '../../app/plugins.svelte.ts';
import type { Translate } from '../../domain/translate.ts';

/** 新しいタスクで一緒に始められるもの。ターミナルで動かすものと、会話。command は、頼むときの名前。 */
export const startersOf = (t: Translate, { starters, agents }: Plugins): { command: string; title: string }[] => [
  ...starters,
  ...agents.map(({ id, name }) => ({ command: `chat.${id}`, title: t('task-agent-chat', { agent: name }) })),
];
