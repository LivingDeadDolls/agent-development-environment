<script module lang="ts">
  /** 合っていたパスワード。アプリを終えるまで覚える（ディスクには書かない） */
  const passwords = new Map<string, string>();
  /** 見ていた所。ペインに書くのは、止まってからなので、すぐに離れても戻れるように */
  const places = new Map<string, string>();
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { on } from 'svelte/events';
  import { getFiles, getFormat, getHost, getTranslate } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import Button from '../../../components/Button.svelte';
  import Dialog from '../../../components/Dialog.svelte';
  import IconButton from '../../../components/IconButton.svelte';
  import SearchField from '../../../components/SearchField.svelte';
  import TextField from '../../../components/TextField.svelte';
  import { baseName } from '../../../domain/document.ts';
  import LinkDialog from './LinkDialog.svelte';
  import type { Pdf } from './pdf.ts';
  import type { ViewProps } from './props.ts';
  import { takeFocus } from './take-focus.svelte.ts';
  import Unshown from './Unshown.svelte';

  /** PDF。中を探せて、前に見ていた所に戻る。中のスクリプトは動かさない。書き換えられたら、同じ所を読み直す。 */
  let { task, file, url, focused, at, onPlace }: ViewProps = $props();
  const t = getTranslate();
  const format = getFormat();
  const { port } = getFiles();
  const host = getHost();
  const key = untrack(() => `${task}\n${file.path}`);
  /** 見ている所を覚えるまで（ミリ秒） */
  const PAUSE = 500;

  let box: HTMLDivElement;
  let pdf = $state.raw<Pdf>();
  let page = $state({ page: 0, count: 0 });
  let scale = $state(1);
  let error = $state<string | null>(null);
  /** パスワードを入れずに、やめた */
  let locked = $state(false);
  let link = $state<string | null>(null);
  /** 今の所。書き換えられて読み直すときに戻る */
  let place = untrack(() => places.get(key) ?? at.place);
  let timer = 0;

  /** パスワードを聞いている間。answer に渡すと、確かめる */
  let asking = $state.raw<((password: string | null) => void) | null>(null);
  let password = $state('');
  /** 確かめた答えを、欄に返す */
  let checked: ((error: string | null) => void) | null = null;
  function askPassword(wrong: boolean): Promise<string | null> {
    checked?.(wrong ? t('error-view-password') : null);
    checked = null;
    return new Promise((answer) => (asking = answer));
  }
  const unlock = () =>
    new Promise<string | null>((done) => {
      checked = done;
      asking!(password);
    });
  /** 閉じた。合っていたなら、もう答えてあるので、何も起きない */
  function cancel() {
    asking?.(null);
    asking = null;
  }

  let turn = 0;
  async function load(own: Pdf) {
    const mine = ++turn;
    [error, locked] = [null, false];
    try {
      const data = await port.bytes(task, file.path);
      // 読む間に、また書き換えられた
      if (mine !== turn) return;
      locked = !(await own.load(data, passwords.get(key), place));
      if (password) passwords.set(key, password);
      // 書き換えられると、見つけた所の印が消える
      if (searching && text) own.find(text);
    } catch (e) {
      // 書きかけの版が読めなくても、もう次の版を読んでいる
      if (mine !== turn) return;
      // 読めたのに見せられない（壊れている）ときは、Message ではない
      const { key, args } = e instanceof Error ? { key: 'pdf-failed', args: {} } : toMessage(e);
      error = format(key, args);
    }
    checked?.(null);
    checked = null;
  }

  /** 「すべてを選択」で選んでいる（WebKit は、body に selectstart を出す） */
  let everything = false;
  const onselectstart = ({ target }: Event) => (everything = target === document.body);
  /** 選べているのは、描いてあるページの文字だけなので、全部のページの文字を写す */
  function oncopy(event: ClipboardEvent) {
    if (!everything || !box.contains(document.activeElement)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    void pdf?.text().then((all) => host.copy(all));
  }

  onMount(() => {
    let gone = false;
    const stops = [on(document, 'selectstart', onselectstart, { capture: true }), on(document, 'copy', oncopy, { capture: true })];
    void import('./pdf.ts').then(({ openPdf }) => {
      if (gone) return;
      pdf = openPdf(box, {
        askPassword,
        onPage: (now, count) => (page = { page: now, count }),
        nameOf: (now) => t('pdf-page', { page: now, count: page.count }),
        onScale: (now) => (scale = now),
        onPlace(now) {
          place = now;
          places.set(key, now);
          clearTimeout(timer);
          timer = window.setTimeout(() => onPlace(now), PAUSE);
        },
        onFound: (count, index) => (found = { count, index }),
      });
    });
    return () => {
      gone = true;
      // 読み終わる前に離れたら、もう見せない
      turn++;
      stops.forEach((stop) => stop());
      clearTimeout(timer);
      pdf?.close();
    };
  });
  $effect(() => {
    void url;
    if (pdf) untrack(() => void load(pdf!));
  });
  takeFocus(
    () => focused,
    () => box,
  );

  let searching = $state(false);
  let text = $state('');
  let found = $state({ count: 0, index: 0 });
  let bar = $state<HTMLElement>();
  /** ⌘F。もう出していれば、打ち直せるように全部を選ぶ */
  export function find() {
    searching = true;
    requestAnimationFrame(() => bar?.querySelector('input')?.select());
  }
  function step(back: boolean) {
    pdf?.find(text, true, back);
  }
  function endSearch() {
    searching = false;
    pdf?.find('');
    box.focus();
  }
  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換の途中のキーと、メニューのキーは、ここでは受けない
    if (event.isComposing || event.keyCode === 229 || event.metaKey) return;
    if (event.key === 'Escape') endSearch();
    else if (event.key === 'Enter') step(event.shiftKey);
    else return;
    event.preventDefault();
  }

  function onclick(event: MouseEvent) {
    const to = (event.target as Element).closest('a')?.getAttribute('href');
    // 文書の中へのリンクは、部品が動かす
    if (!to || to.startsWith('#')) return;
    event.preventDefault();
    if (/^(https?|mailto):/.test(to)) link = to;
  }
  // ピンチと、⌘ を押しながらのスクロール。既定の動き（画面全体の拡大）を止めるので、passive にしない
  let pinched = 1;
  const listen = (el: HTMLElement) => {
    const pinch = (event: Event) => {
      event.preventDefault();
      // WebKit だけのもので、標準の型には無い
      const { scale: now, clientX, clientY } = event as unknown as { scale: number; clientX: number; clientY: number };
      if (event.type === 'gesturechange') pdf?.scale(now / pinched, clientX, clientY);
      pinched = now;
    };
    const stops = [
      on(
        el,
        'wheel',
        (event) => {
          if (!event.metaKey && !event.ctrlKey) return;
          event.preventDefault();
          pdf?.scale(Math.exp(-event.deltaY / 200), event.clientX, event.clientY);
        },
        { passive: false },
      ),
      on(el, 'gesturestart' as 'click', pinch),
      on(el, 'gesturechange' as 'click', pinch),
    ];
    return () => stops.forEach((stop) => stop());
  };
</script>

<div class="pdf">
  {#if searching}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div bind:this={bar} class="bar" role="search" {onkeydown}>
      <SearchField label={t('file-find')} bind:value={text} oninput={() => pdf?.find(text)} />
      <span role="status">{text && (found.count ? t('find-count', found) : t('find-none'))}</span>
      <IconButton icon="arrow-up" label={t('find-previous')} disabled={!found.count} onclick={() => step(true)} />
      <IconButton icon="arrow-down" label={t('find-next')} disabled={!found.count} onclick={() => step(false)} />
      <IconButton icon="close" label={t('dialog-close')} onclick={endSearch} />
    </div>
  {/if}
  <div class={['room', { hidden: error !== null || locked }]}>
    <!-- リンクのクリックだけを受ける -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex -->
    <div bind:this={box} class="box" role="region" tabindex="0" aria-label={baseName(file.path)} {onclick} {@attach listen}><div class="pdfViewer"></div></div>
    {#if page.count}
      <div class="tools">
        <span>{t('pdf-page', page)}</span>
        <IconButton icon="minus" label={t('zoom-out')} onclick={() => pdf?.zoom('out')} />
        <span class="scale">{t('zoom-scale', { percent: Math.round(scale * 100) })}</span>
        <IconButton icon="plus" label={t('zoom-in')} onclick={() => pdf?.zoom('in')} />
        <IconButton icon="expand" label={t('pdf-fit')} onclick={() => pdf?.zoom('fit')} />
        <IconButton icon="search" label={t('file-find')} onclick={find} />
      </div>
    {/if}
  </div>
  {#if error}
    <Unshown {task} path={file.path} reason={error} />
  {:else if locked}
    <div class="locked"><Button label={t('archive-password-title')} onclick={() => void load(pdf!)} /></div>
  {/if}
</div>
{#if asking}
  <Dialog title={t('archive-password-title')} submit={t('archive-password-submit')} cancel={t('dialog-cancel')} disabled={!password} run={unlock} onClose={cancel}>
    <TextField label={t('archive-password')} type="password" bind:value={password} />
  </Dialog>
{/if}
{#if link}<LinkDialog url={link} onClose={() => (link = null)} />{/if}

<style>
  .pdf {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .bar {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1) var(--space-2);
    border-block-end: 1px solid var(--line);
    background: var(--panel);
  }

  .bar span {
    min-width: 64px;
    color: var(--muted);
    font-size: var(--text-s);
    text-align: end;
    white-space: nowrap;
  }

  .room {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .hidden {
    display: none;
  }

  .box {
    position: absolute;
    inset: 0;
    /* 縦を auto にすると、いつもスクロールバーを出す設定で、幅に合わせるたびに、出たり消えたりし続けることがある */
    overflow: auto scroll;
    outline: none;
  }

  .tools {
    position: absolute;
    right: var(--space-4);
    bottom: var(--space-3);
    display: flex;
    gap: 2px;
    align-items: center;
    padding: 2px var(--space-1) 2px var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .scale {
    min-width: 40px;
    text-align: center;
  }

  .locked {
    display: grid;
    flex: 1;
    place-items: center;
  }

  /* ここから下は、pdf.js（web/pdf_viewer.css）の決まりのうち、使うもの。全部を読むと、ほかの画面にも効く */
  .box :global {
    .pdfViewer {
      --scale-factor: 1;
      padding-block: var(--space-2);
    }

    .page {
      --user-unit: 1;
      --total-scale-factor: calc(var(--scale-factor) * var(--user-unit));
      --scale-round-x: 1px;
      --scale-round-y: 1px;
      position: relative;
      margin: 0 auto var(--space-2);
      background: var(--paper);
      direction: ltr;
    }

    .canvasWrapper {
      overflow: hidden;
      width: 100%;
      height: 100%;
    }

    .canvasWrapper canvas {
      position: absolute;
      inset: 0;
      display: block;
      width: 100%;
      height: 100%;
      contain: content;
    }

    .textLayer {
      --min-font-size: 1;
      --text-scale-factor: calc(var(--total-scale-factor) * var(--min-font-size));
      --min-font-size-inv: calc(1 / var(--min-font-size));
      position: absolute;
      inset: 0;
      z-index: 0;
      overflow: clip;
      line-height: 1;
      text-align: initial;
      text-size-adjust: none;
      transform-origin: 0 0;
      color-scheme: only light;
      user-select: text;
    }

    .textLayer :is(span, br) {
      position: absolute;
      color: transparent;
      white-space: pre;
      cursor: text;
      transform-origin: 0 0;
    }

    .textLayer > :not(.markedContent),
    .textLayer .markedContent span:not(.markedContent) {
      --font-height: 0;
      --scale-x: 1;
      --rotate: 0deg;
      z-index: 1;
      font-size: calc(var(--text-scale-factor) * var(--font-height));
      transform: rotate(var(--rotate)) scaleX(var(--scale-x)) scale(var(--min-font-size-inv));
    }

    .textLayer .markedContent {
      display: contents;
    }

    .textLayer .highlight {
      margin: -1px;
      padding: 1px;
      border-radius: var(--radius-s);
      background: color-mix(in srgb, var(--warn) 45%, transparent);
    }

    .textLayer .highlight.appended {
      position: initial;
    }

    .textLayer .highlight.selected {
      background: color-mix(in srgb, var(--accent) 60%, transparent);
      scroll-margin-block-start: 50px;
    }

    .textLayer ::selection {
      background: color-mix(in srgb, AccentColor, transparent 50%);
      color: transparent;
    }

    .textLayer .endOfContent {
      position: absolute;
      inset: 100% 0 0;
      z-index: 0;
      display: block;
      cursor: default;
      user-select: none;
    }

    .textLayer.selecting .endOfContent {
      top: 0;
    }

    [data-main-rotation='90'] {
      transform: rotate(90deg) translateY(-100%);
    }

    [data-main-rotation='180'] {
      transform: rotate(180deg) translate(-100%, -100%);
    }

    [data-main-rotation='270'] {
      transform: rotate(270deg) translateX(-100%);
    }

    .annotationLayer {
      position: absolute;
      inset: 0 auto auto 0;
      transform-origin: 0 0;
      pointer-events: none;
      color-scheme: only light;
    }

    .annotationLayer section {
      position: absolute;
      box-sizing: border-box;
      margin: 0;
      pointer-events: auto;
      text-align: initial;
      transform-origin: 0 0;
      user-select: none;
    }

    .annotationLayer .linkAnnotation > a {
      position: absolute;
      inset: 0;
      width: 100%;
      height: 100%;
    }

    .annotationLayer .linkAnnotation > a:hover {
      background: color-mix(in srgb, var(--accent) 25%, transparent);
    }

    .annotationLayer :is(.annotationContent, .textAnnotation img, section svg) {
      position: absolute;
      inset: 0;
      width: 100%;
      height: 100%;
    }

    .annotationLayer .annotationContent {
      pointer-events: none;
    }

    /* 付箋の吹き出し。紙の上なので、ダークでも、紙の色と黒い文字 */
    .annotationLayer .popupAnnotation {
      width: max-content;
      max-width: 45%;
      pointer-events: none;
    }

    .annotationLayer .popup {
      padding: calc(6px * var(--total-scale-factor));
      background: color-mix(in srgb, var(--warn) 25%, var(--paper));
      box-shadow: var(--shadow-float);
      color: var(--ink);
      font-size: var(--text-s);
      cursor: pointer;
      pointer-events: auto;
      user-select: text;
    }

    .annotationLayer .popup .title {
      font-weight: 600;
    }
  }
</style>
