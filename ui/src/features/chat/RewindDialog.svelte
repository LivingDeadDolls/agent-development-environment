<script lang="ts">
  import { onMount } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getAttempt, getFormat, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Dialog from '../../components/Dialog.svelte';
  import PickList from '../../components/PickList.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Plan, Planned } from '../../domain/chat.ts';
  import type { Message } from '../../domain/translate.ts';

  /**
   * 会話を戻す前に、変わるファイルを見せて確かめる。number は、どの指示の前まで戻すか。null なら、前に戻したのを、元に戻す。
   * onMoved には、戻した指示の文と、戻せなかったファイルを渡す。
   */
  let { chat, number, onMoved, onClose }: { chat: Chat; number: number | null; onMoved: (text: string, left: string[]) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const attempt = getAttempt();
  /** 調べ終わるまで undefined。記録が無ければ null */
  let plan = $state.raw<Plan | null>();
  let error = $state.raw<Message | null>(null);
  let withFiles = $state(true);
  /** 一緒に戻すファイル。エージェントだけが変えたものは、初めから選んでおく */
  let own = $state<string[]>([]);
  let outside = $state<string[]>([]);

  const usable = (all: Planned[]) => all.filter(({ how }) => how !== 'unsaved');
  async function look() {
    try {
      plan = await chat.port.plan(chat.id, number);
      own = usable(plan?.files ?? []).filter(({ outside }) => !outside).map(({ path }) => path);
      outside = [];
    } catch (e) {
      plan = null;
      error = toMessage(e);
    }
  }
  onMount(look);

  const label = (how: Planned['how']): string => (how === 'added' ? t('chat-rewind-how-added') : how === 'deleted' ? t('chat-rewind-how-deleted') : t('chat-rewind-how-changed'));
  const picks = (all: Planned[]) => usable(all).map(({ path, how }) => ({ value: path, name: path, detail: label(how) }));
  const ownPicks = $derived(picks(plan?.files.filter(({ outside }) => !outside) ?? []));
  const outsidePicks = $derived(picks(plan?.files.filter(({ outside }) => outside) ?? []));
  const unsaved = $derived(plan?.files.filter(({ how }) => how === 'unsaved').map(({ path }) => path) ?? []);

  async function run() {
    const files = plan && withFiles ? [...own, ...outside] : [];
    const failed = await attempt(async () => {
      const { text, left } = await chat.port.move(chat.id, number, files, plan?.seen ?? '');
      onMoved(text, left);
    });
    // 見せた後に変わっていたら、今の様子を見せ直す
    if (failed !== null) await look();
    return failed;
  }
</script>

<Dialog title={number === null ? t('chat-undo-title') : t('chat-rewind-title')} submit={number === null ? t('chat-undo') : t('chat-rewind-submit')} cancel={t('dialog-cancel')} disabled={plan === undefined} {run} {onClose}>
  <div class="body">
    {#if number !== null}<p>{t('chat-rewind-detail')}</p>{/if}
    {#if error}
      <p class="error">{format(error.key, error.args)}</p>
    {:else if plan === null}
      <p>{t('chat-rewind-unrecorded')}</p>
    {:else if plan && !plan.files.length}
      <p>{t('chat-rewind-none')}</p>
    {:else if plan}
      <SwitchField label={t('chat-rewind-files')} bind:checked={withFiles} />
      {#if withFiles}
        <div class="files">
          {#if ownPicks.length}<PickList label={t('chat-rewind-files')} picks={ownPicks} many bind:chosen={own} />{/if}
          {#if outsidePicks.length}
            <p>{t('chat-rewind-outside')}</p>
            <PickList label={t('chat-rewind-outside')} picks={outsidePicks} many bind:chosen={outside} />
          {/if}
          {#if unsaved.length}<p>{t('chat-rewind-unsaved', { files: unsaved.join(', ') })}</p>{/if}
        </div>
      {/if}
      {#if plan.committed}<p>{t('chat-rewind-committed')}</p>{/if}
    {/if}
  </div>
</Dialog>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }

  .error {
    color: var(--err);
  }

  .files {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    overflow-y: auto;
    max-height: 40vh;
  }
</style>
