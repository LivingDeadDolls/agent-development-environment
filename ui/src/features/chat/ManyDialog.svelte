<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextAreaField from '../../components/TextAreaField.svelte';
  import type { View } from '../../domain/chat.ts';
  import type { Plugin } from '../../domain/plugin.ts';

  /** 同じ指示を、選んだエージェントのそれぞれに送る。 */
  let { chat, view, agents, onClose }: { chat: Chat; view: View; agents: Pick<Plugin, 'id' | 'name'>[]; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  // svelte-ignore state_referenced_locally
  const chosen = $state(Object.fromEntries(agents.map(({ id }) => [id, true])));
  const picked = $derived(agents.map(({ id }) => id).filter((id) => chosen[id]));
  const { draft } = $derived(chat);

  const run = () =>
    attempt(async () => {
      const [first] = await draft.sendToMany(picked);
      await workspace.reload();
      workspace.show(first!);
    });
</script>

<Dialog title={t('chat-many-title')} submit={t('chat-many-submit')} cancel={t('dialog-cancel')} disabled={!picked.length || !(draft.text.trim() || view.attachments.length)} {run} {onClose}>
  <TextAreaField label={t('chat-input')} bind:value={draft.text} />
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
