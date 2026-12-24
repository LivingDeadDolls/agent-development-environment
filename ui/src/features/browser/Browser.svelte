<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getFormat, getHost, getPages, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import type { PageAct } from '../../ports/pages.ts';
  import Asking from './Asking.svelte';
  import Toolbar from './Toolbar.svelte';

  /**
   * アプリの中のブラウザー。ページは、画面の下に敷いてある WebKit のもので、ここは穴（.hole）を開けて見せる。
   * ページは、ほかのタブに移っても動き続ける（隠れている間は休む）。
   */
  let { task, pane, data, focused }: { task: number; pane: number; data: unknown; focused: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const pages = getPages();
  const workspace = getWorkspace();
  const host = getHost();
  const tab = $derived(`${task}.${pane}`);
  const page = $derived(pages.of(tab, data));
  const asked = $derived(!!page.asking);

  let root: HTMLDivElement;
  let toolbar: Toolbar;
  let hole = $state<HTMLDivElement>();

  const attempt = (act: Promise<unknown>) => void act.catch((e) => (workspace.error = toMessage(e)));
  function go(typed: string) {
    attempt(pages.port.go(tab, typed));
    enter();
  }
  function act(what: PageAct, fresh = false) {
    attempt(pages.port.act(tab, what, fresh));
    enter();
  }

  const answer = (yes: boolean, text: string) => attempt(pages.port.answer(tab, yes, text));

  /** キーボードを、ページに渡す。画面の欄（検索欄など）で打っている途中なら、奪わない。 */
  function enter() {
    const at = document.activeElement;
    const resting = !at || at === document.body || at === root.closest('[data-pane]');
    if (hole && focused && !pages.covered && !asked && resting) pages.port.focus(tab);
  }

  $effect(() => {
    if (hole) return pages.open(hole, () => ({ task, pane, url: page.url }));
  });
  // 使うペインになったとき、ページが出たとき、ダイアログを閉じたとき、ページが聞いたことに答えたとき
  $effect(() => {
    if (!hole || !focused || pages.covered || asked) return;
    // 外からの操作で替わったときは、打っていた欄にフォーカスが戻る（TabArea の reload）。その後で決める
    const timer = setTimeout(enter);
    return () => {
      clearTimeout(timer);
      pages.port.focus(null);
    };
  });
  // 何も開いていないタブでは、すぐに打てるように
  $effect(() => {
    if (focused && !page.url && !pages.covered) toolbar.edit();
  });
  // ページの中を押した
  $effect(() => {
    if (pages.focused !== tab || !hole) return;
    const { activeElement } = document;
    // 欄に、キーボードのある所の枠を残さない
    if (root.contains(activeElement)) (activeElement as HTMLElement).blur();
    // このペインを使い始めた（PaneView）
    untrack(() => hole?.dispatchEvent(new FocusEvent('focusin', { bubbles: true })));
  });

  onMount(() =>
    host.onMenu((command) => {
      if (!focused || document.querySelector('dialog[open]')) return;
      if (command === 'page-address') toolbar.edit();
      else if (command === 'page-reload') act('reload');
      else if (command === 'page-back') act('back');
      else if (command === 'page-forward') act('forward');
    }),
  );
</script>

<div class="browser" bind:this={root}>
  <Toolbar bind:this={toolbar} {page} onGo={go} onAct={act} onLeave={enter} />
  {#if page.problem}
    <div class="message" role="alert">
      <p>{format(page.problem.key, page.problem.args)}</p>
      <Button label={t('browser-reload')} icon="reload" onclick={() => act('reload')} />
    </div>
  {:else if page.url}
    <div class="hole" role="presentation" bind:this={hole}></div>
    {#if page.asking}
      <!-- 同じものの間は、作り直さない（打っている途中のものが消える） -->
      {#key JSON.stringify(page.asking)}<Asking asking={page.asking} {focused} onAnswer={answer} />{/key}
    {/if}
  {:else}
    <div class="message"></div>
  {/if}
</div>

<style>
  .browser {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  /* 何も塗らない。下に敷いたページが見える */
  .hole {
    flex: 1;
    min-height: 0;
  }

  /* 使っていないペインの、暗くする分（PaneView）。ページは画面の外にあるので、上から重ねる。0.6 を掛けられて、ほかと同じ濃さになる */
  :global(.idle) .hole {
    background: color-mix(in srgb, var(--panel) 66%, transparent);
  }

  .message {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-4);
    align-items: center;
    justify-content: center;
    min-height: 0;
    padding: var(--space-4);
    background: var(--panel-veil);
    color: var(--muted);
    font-size: var(--text-m);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
    text-align: center;
  }
</style>
