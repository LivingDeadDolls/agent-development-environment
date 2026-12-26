<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getPages, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Asking } from '../../domain/page.ts';

  /** ページが聞いていること。答えるまで、ページは止まっている。ほかのタブとアプリは使える。 */
  let { asking, focused, onAnswer }: { asking: Asking; focused: boolean; onAnswer: (yes: boolean, text: string, always: boolean) => void } = $props();
  const t = getTranslate();
  const pages = getPages();
  const id = $props.id();
  let text = $state(untrack(() => asking.usual));
  let [user, password] = $state(['', '']);
  let always = $state(false);
  const { question, site } = $derived(asking);
  /** 許してよいか聞くもの。答えを覚えられる */
  const wish = $derived.by(() => {
    if (question === 'app') return t('page-asks-app', { app: asking.text });
    if (question === 'camera') return t('page-asks-camera');
    if (question === 'microphone') return t('page-asks-microphone');
    return question === 'both' ? t('page-asks-both') : null;
  });
  const answer = (yes: boolean) => onAnswer(yes, question === 'login' ? `${user}\n${password}` : text, always);
  let form: HTMLFormElement;

  /** 出てから、許せるようになるまで（ミリ秒）。ページを続けて押している途中に出して、押させることができる */
  const HOLD = 600;
  let held = $state(untrack(() => wish !== null));
  onMount(() => {
    // 許してよいかには、打っている途中の Enter や空白で答えないように、ボタンではなく、札が受け取る
    if (focused) (wish === null ? form.querySelector<HTMLElement>('input, [type="submit"]') : form.parentElement)?.focus();
    const timer = setTimeout(() => (held = false), HOLD);
    return () => clearTimeout(timer);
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
    answer(false);
  }}
>
  <form
    bind:this={form}
    onsubmit={(event) => {
      event.preventDefault();
      if (!held) answer(true);
    }}
  >
    <b {id}>{question === 'login' ? t('page-asks-login', { site }) : t('browser-asking', { site })}</b>
    {#if wish}
      <p>{wish}</p>
      {#if asking.origin}<SwitchField label={t('page-asks-always')} bind:checked={always} />{/if}
    {:else if question === 'login'}
      {#if asking.text}<p>{asking.text}</p>{/if}
      <TextField label={t('page-login-user')} autocomplete="off" bind:value={user} />
      <TextField label={t('page-login-password')} type="password" bind:value={password} />
    {:else if question === 'prompt'}
      <TextField label={asking.text} bind:value={text} />
    {:else}
      <p>{asking.text}</p>
    {/if}
    <div class="actions">
      {#if question !== 'alert'}<Button label={wish ? t('page-asks-refuse') : t('dialog-cancel')} onclick={() => answer(false)} />{/if}
      <Button label={wish ? t('page-asks-allow') : t('browser-asking-ok')} type="submit" primary disabled={held} />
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
    /* 許してよいかを聞くときに、札そのものがキーボードを受け取る */
    outline: none;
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
