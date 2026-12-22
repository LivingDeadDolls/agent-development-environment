<script lang="ts">
  import { onMount } from 'svelte';
  import { getFormat, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { Message } from '../../domain/translate.ts';
  import type { Project } from '../../domain/workspace.ts';

  let { project, onClose }: { project: Project; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const workspace = getWorkspace();

  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let title = $state('');
  let error = $state.raw<Message | null>(null);
  let busy = $state(false);

  onMount(() => {
    dialog.showModal();
    input.focus();
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = null;
    try {
      const task = await workspace.addTask(project.id, title);
      // 閉じてから開く。閉じるとフォーカスが元のボタンに戻るので、逆だとターミナルに入力できない
      dialog.close();
      workspace.task = task;
    } catch (e) {
      error = toMessage(e);
      busy = false;
    }
  }
</script>

<!--
  外側（背景）を押しても閉じる。キーボードでは Escape で閉じる。保存中は閉じない（取り消せていないのに、取り消したように見える）。
  click で見ると、入力欄の文字を選ぶドラッグを外で離したときも閉じてしまう
-->
<dialog
  bind:this={dialog}
  onclose={onClose}
  oncancel={(event) => busy && event.preventDefault()}
  onpointerdown={(event) => event.target === dialog && !busy && dialog.close()}
  aria-labelledby="new-task"
>
  <!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
  <form onsubmit={submit}>
    <h2 id="new-task">{t('task-new', { project: project.name })}</h2>
    <div class="field">
      <label for="new-task-title">{t('task-title')}</label>
      <input bind:this={input} id="new-task-title" bind:value={title} placeholder={t('task-title-example')} autocomplete="off" required />
    </div>
    {#if error}<p role="alert">{format(error.key, error.args)}</p>{/if}
    <div class="actions">
      <button type="button" class="button" disabled={busy} onclick={() => dialog.close()}>{t('dialog-cancel')}</button>
      <button class="button primary" disabled={!title.trim() || busy}>{t('task-create')}</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: min(620px, 94vw);
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
    box-shadow: 0 25px 50px -12px rgb(0 0 0 / 0.25);
    color: var(--fg);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.5);
    backdrop-filter: blur(4px);
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 20px;
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    font-size: 14px;
    font-weight: 600;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  label {
    color: var(--muted);
    font-size: 11px;
  }

  input {
    padding: 6px 12px;
    border: 1px solid var(--line);
    border-radius: 6px;
    outline: none;
    background: var(--bg);
    color: inherit;
    font: inherit;
    font-size: 14px;
  }

  input:focus {
    border-color: var(--accent);
  }

  p {
    color: var(--err);
    font-size: 12px;
  }

  .actions {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
  }
</style>
