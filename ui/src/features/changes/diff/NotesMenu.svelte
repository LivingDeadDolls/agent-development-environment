<script lang="ts">
  import { agentsIn, type Agent } from '../../../app/agents.ts';
  import { getLayouts, getPlugins, getTranslate } from '../../../app/context.ts';
  import type { TaskReview } from '../../../app/reviews.svelte.ts';
  import { terminalTitle } from '../../../app/terminal-title.ts';
  import Icon from '../../../components/Icon.svelte';
  import MenuList, { type MenuItem } from '../../../components/MenuList.svelte';
  import { split } from '../../../domain/changes.ts';
  import type { Note } from '../../../domain/review.ts';

  /** 差分に付けたメモの数と、エージェントに渡すメニュー。onShow は、メモのある所を見せる。 */
  let { task, review, onShow }: { task: number; review: TaskReview; onShow: (note: Note) => void } = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const layouts = getLayouts();
  const id = $props.id();
  /** 一覧に出す、メモの初めの文字の数 */
  const SHOWN = 40;
  const { notes } = $derived(review.now);
  const left = $derived(notes.filter(({ sent }) => !sent).length);
  let agents = $state.raw<Agent[]>([]);
  let sending = $state(false);

  /** メニューを開くときに聞く */
  const look = async () => void (agents = await agentsIn(task, layouts, plugins.isAgent).catch(() => []));
  async function send(to: { tab: string } | { agent: string }) {
    if (sending) return;
    sending = true;
    await review.send(to);
    sending = false;
  }

  const items = $derived.by((): MenuItem[] => {
    const face = (icon: string | null): MenuItem['icon'] => (icon ? { image: icon } : 'plug');
    const items: MenuItem[] = [];
    if (left) {
      items.push(...agents.map(({ tab, label }) => ({ label: t('note-send', { name: terminalTitle(t, label) }), icon: face(plugins.iconOf(label.command)), onclick: () => void send({ tab }) })));
      items.push(...plugins.starters.map(({ plugin, title, icon }) => ({ label: t('note-send-new', { name: title }), icon: face(icon), onclick: () => void send({ agent: plugin }) })));
    }
    const line = (note: Note) => `${split(note.path).name}:${note.from} ${note.text.split('\n', 1)[0]!.slice(0, SHOWN)}`;
    items.push({ label: t('note-list'), lined: !!items.length, submenu: notes.map((note) => ({ label: line(note), badge: note.sent ? t('note-sent') : null, onclick: () => onShow(note) })) });
    const sent = notes.filter(({ sent }) => sent).map((note) => note.id);
    if (sent.length) items.push({ label: t('note-remove-sent'), onclick: () => void review.act({ do: 'remove', notes: sent }) });
    return items;
  });
</script>

{#if notes.length}
  <button type="button" class={{ left }} popovertarget={id} aria-haspopup="menu" aria-label={t('note-menu', { count: left })} data-tooltip={t('note-menu', { count: left })} disabled={sending} onpointerdowncapture={(event) => event.preventDefault()} onpointerdown={look} onkeydown={look}>
    <Icon name="comment" size={14} />{#if left}{left}{/if}
  </button>
  <MenuList {id} label={t('note-menu', { count: left })} {items} />
{/if}

<style>
  button {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    height: 24px;
    padding-inline: 6px;
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .left {
    color: var(--accent);
  }

  button:hover:enabled {
    background: var(--raised);
  }
</style>
