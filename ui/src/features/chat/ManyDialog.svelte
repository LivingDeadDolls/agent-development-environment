<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Plugin } from '../../domain/plugin.ts';

  /** 入力欄に書いた指示を送るエージェントを、いくつか選ぶ。 */
  let { chat, agents, onClose }: { chat: Chat; agents: Pick<Plugin, 'id' | 'name'>[]; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  // svelte-ignore state_referenced_locally
  const chosen = $state(Object.fromEntries(agents.map(({ id }) => [id, true])));
  const picked = $derived(agents.map(({ id }) => id).filter((id) => chosen[id]));
  /** 閉じた後に開くタスク */
  let opening: number | undefined;

  const run = () =>
    attempt(async () => {
      [opening] = await chat.draft.sendToMany(picked);
      await workspace.reload();
    });

  function close() {
    onClose();
    if (opening !== undefined) workspace.show(opening);
  }
</script>

<Dialog title={t('chat-many-title')} submit={t('chat-many-submit')} cancel={t('dialog-cancel')} disabled={!picked.length} {run} onClose={close}>
  {#each agents as { id, name } (id)}<SwitchField label={name} bind:checked={chosen[id]!} />{/each}
  <p>{t('chat-many-detail')}</p>
</Dialog>

<style>
  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
