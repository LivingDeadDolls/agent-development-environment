<script lang="ts">
  import { getChats, getPanel, getTranslate, getWorkspace } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { Phase } from '../../domain/chat.ts';

  /** 入力欄の下の、作業フォルダと今のブランチ。押すと、ソース管理を開く（ブランチは、そこで切り替える）。 */
  let { task, phase }: { task: number; phase: Phase } = $props();
  const t = getTranslate();
  const chats = getChats();
  const panel = getPanel();
  const { board } = $derived(getWorkspace());
  const own = $derived(board.tasks.find(({ id }) => id === task));
  const folder = $derived((own?.folder ?? board.projects.find(({ id }) => id === own?.project)?.path ?? '').split('/').at(-1));
  let branch = $state<string | null>(null);

  const look = () => void chats.branch(task).then((name) => (branch = name)).catch(() => {});
  // エージェントが切り替えることも、外で切り替えることもある
  $effect(() => {
    void phase;
    look();
  });
</script>

<svelte:window onfocus={look} />

{#if branch}
  <button type="button" aria-label={t('chat-branch', { branch })} onclick={() => panel.show('changes')}>
    <Icon name="folder" size={12} /><span>{folder}</span>
    <Icon name="branch" size={12} /><span>{branch}</span>
  </button>
{/if}

<style>
  button {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    align-self: flex-start;
    max-width: 100%;
    margin-block: calc(-1 * var(--space-1));
    padding: 2px var(--space-2);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
  }

  button:hover {
    background: var(--raised);
    color: var(--fg);
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  span:first-of-type {
    margin-inline-end: var(--space-1);
  }
</style>
