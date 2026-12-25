<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getPlugins, getQuicks, getTranslate } from '../../app/context.ts';
  import { waysOf } from '../../app/quicks.svelte.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { QuickText } from '../../domain/quick.ts';

  /** よく使うコマンドを足すか、書き換える。 */
  interface Props {
    /** 初めに入れておくもの。名前が空なら、新しく足す */
    quick: QuickText;
    /** もう使っている名前 */
    names: string[];
    project: number | null;
    onClose: () => void;
  }
  let { quick, names, project, onClose }: Props = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const plugins = getPlugins();
  const quicks = getQuicks();
  const was = untrack(() => quick.name);
  let [name, run, to] = $state(untrack(() => [quick.name, quick.run, quick.to]));
  const taken = $derived(name.trim() !== was && names.includes(name.trim()));
  /** エージェントへの指示 */
  const asks = $derived(to.includes('.'));

  /** 1 行のものが多いので、Enter で保存し、Shift+Enter で改行する。日本語の変換を確定する Enter では、保存しない */
  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    // 足りないものがあれば、ボタンが押せないので、送られない
    event.currentTarget.form?.querySelector<HTMLButtonElement>('[type="submit"]')?.click();
  }
</script>

<Dialog
  title={was ? t('quick-edit-title') : t('quick-add-title')}
  submit={t('quick-save')}
  cancel={t('dialog-cancel')}
  disabled={!name.trim() || !run.trim() || taken}
  run={() => attempt(() => quicks.port.set({ name, run, to }, project, was || null))}
  {onClose}
>
  <TextField label={t('quick-name')} bind:value={name} placeholder={t('quick-name-example')} required aria-describedby={taken ? 'quick-taken' : undefined} />
  {#if taken}<p id="quick-taken" role="alert">{t('quick-taken')}</p>{/if}
  <SelectField label={t('quick-to')} bind:value={to} options={waysOf(t, plugins, to)} />
  <label>
    {asks ? t('quick-prompt') : t('quick-run')}
    <span><TextArea label={asks ? t('quick-prompt') : t('quick-run')} bind:value={run} placeholder={asks ? t('quick-prompt-example') : t('quick-run-example')} required {onkeydown} /></span>
  </label>
</Dialog>

<style>
  p {
    margin: 0;
    color: var(--err);
    font-size: var(--text-m);
  }

  /* TextField とそろえる */
  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--muted);
    font-size: var(--text-s);
  }

  span {
    max-height: 30vh;
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    color: var(--fg);
    font-size: var(--text-xl);
  }

  span:focus-within {
    border-color: var(--focus);
  }
</style>
