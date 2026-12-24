<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getPages, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Asking } from '../../domain/page.ts';

  /** ページが出した、alert・confirm・prompt。答えるまで、ページは止まっている。ほかのタブとアプリは使える。 */
  let { asking, focused, onAnswer }: { asking: Asking; focused: boolean; onAnswer: (yes: boolean, text: string) => void } = $props();
  const t = getTranslate();
  const pages = getPages();
  const id = $props.id();
  let text = $state(untrack(() => asking.usual));
  let form: HTMLFormElement;

  onMount(() => {
    if (focused) form.querySelector<HTMLElement>('input, [type="submit"]')?.focus();
  });
</script>

<div
  class="asking"
  role="alertdialog"
  aria-labelledby={id}
  tabindex="-1"
  {@attach pages.over}
  onkeydown={(event) => {
    // 日本語の変換をやめる Escape は、変換だけをやめる
    if (event.key !== 'Escape' || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    onAnswer(false, '');
  }}
>
  <form
    bind:this={form}
    onsubmit={(event) => {
      event.preventDefault();
      onAnswer(true, text);
    }}
  >
    <b {id}>{t('browser-asking', { site: asking.site })}</b>
    {#if asking.question === 'prompt'}
      <TextField label={asking.text} bind:value={text} />
    {:else}
      <p>{asking.text}</p>
    {/if}
    <div class="actions">
      {#if asking.question !== 'alert'}<Button label={t('dialog-cancel')} onclick={() => onAnswer(false, '')} />{/if}
      <Button label={t('browser-asking-ok')} type="submit" primary />
    </div>
  </form>
</div>

<style>
  .asking {
    position: absolute;
    inset-block-start: var(--space-3);
    inset-inline: 0;
    display: flex;
    width: 420px;
    max-width: calc(100% - 2 * var(--space-4));
    max-height: calc(100% - 2 * var(--space-3));
    box-sizing: border-box;
    margin-inline: auto;
    padding: var(--space-4);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    font-size: var(--text-m);
  }

  form {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  b {
    overflow-wrap: anywhere;
    font-weight: 600;
  }

  /* ページが書いた文。長くても、ボタンが隠れないように */
  p {
    overflow-y: auto;
    min-height: 0;
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    line-height: 1.5;
  }

  .actions {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
  }
</style>
