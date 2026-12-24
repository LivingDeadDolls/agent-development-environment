<script lang="ts">
  import { untrack } from 'svelte';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import PickList from '../../components/PickList.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Answers, Field, Question } from '../../domain/chat.ts';

  /** エージェントの質問。欄を埋めて送るか、答えずに進める。 */
  let { question, busy, onAnswer }: { question: Question; busy: boolean; onAnswer: (answers: Answers | null) => void } = $props();
  const t = getTranslate();

  /** 欄ごとの、入力した値。選ぶものは、選んだものの一覧 */
  const first = ({ kind, default: value }: Field): string | boolean | string[] => {
    if (kind === 'switch') return value === true;
    if (kind === 'one' || kind === 'many') return [value ?? []].flat().map(String);
    return value === null || value === undefined ? '' : String(value);
  };
  const typed = $state(untrack(() => Object.fromEntries(question.fields.map((field) => [field.key, first(field)]))));

  /** 答えとして渡す値。空なら undefined */
  function value({ key, kind }: Field): unknown {
    const now = typed[key]!;
    if (kind === 'switch') return now;
    if (kind === 'many') return (now as string[]).length ? now : undefined;
    if (kind === 'one') return (now as string[])[0];
    if (now === '') return undefined;
    return kind === 'text' ? now : Number(now);
  }
  const answers = $derived(Object.fromEntries(question.fields.map((field) => [field.key, value(field)]).filter(([, one]) => one !== undefined)));
  const missing = $derived(question.fields.some(({ key, required }) => required && !(key in answers)));

  function onsubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!busy && !missing) onAnswer(answers);
  }
</script>

<!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
<form {onsubmit}>
  <b>{question.message}</b>
  <div class="fields">
    {#each question.fields as { key, title, detail, kind, picks } (key)}
      <div class="field">
        {#if kind === 'one' || kind === 'many'}
          {#if title || detail}<span class="title">{title || detail}</span>{/if}
          {#if title && detail}<small>{detail}</small>{/if}
          <PickList label={title || question.message} {picks} many={kind === 'many'} bind:chosen={typed[key] as string[]} />
        {:else if kind === 'switch'}
          <SwitchField label={title || detail || key} {detail} bind:checked={typed[key] as boolean} />
        {:else}
          <TextField label={detail || title || key} type={kind === 'text' ? 'text' : 'number'} step={kind === 'integer' ? 1 : 'any'} bind:value={typed[key] as string} />
        {/if}
      </div>
    {/each}
  </div>
  <div class="buttons">
    <Button label={t('chat-question-skip')} disabled={busy} onclick={() => onAnswer(null)} />
    <Button label={t('chat-question-submit')} type="submit" primary disabled={busy || missing} />
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 0;
  }

  b {
    font-weight: 600;
    line-height: 1.6;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: text;
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    overflow-y: auto;
    min-height: 0;
  }

  .field {
    display: grid;
    gap: var(--space-1);
  }

  .title {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  small {
    color: var(--muted);
    font-size: var(--text-s);
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex: none;
    gap: var(--space-2);
    justify-content: flex-end;
  }
</style>
