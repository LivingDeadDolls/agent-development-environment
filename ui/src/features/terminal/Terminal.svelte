<script module lang="ts">
  /** ほかのタブへ移る前に、下から何行さかのぼって読んでいたか（ペインごと） */
  const readings = new Map<string, number>();
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttach, getHost, getOpenLink, getPages, getPlugins, getSettings, getTerminals, getTranslate, getWorkspace } from '../../app/context.ts';
  import { elementAt } from '../../app/element-at.ts';
  import { toMessage } from '../../app/to-message.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import FindBar from '../../components/FindBar.svelte';
  import LinkCard from '../../components/LinkCard.svelte';
  import MenuList, { type MenuItem } from '../../components/MenuList.svelte';
  import { isWeb } from '../../domain/links.ts';
  import type { LinkPreview } from '../../domain/page.ts';
  import { droppedText } from '../../domain/shell-path.ts';
  import { isSeeThrough } from '../../domain/backdrop.ts';
  import { themeCss } from '../../domain/theme.ts';
  import { message, type Message } from '../../domain/translate.ts';
  import type { TerminalSession, TerminalSink } from '../../ports/terminal.ts';
  import { createScreen, type Screen } from './screen.ts';
  import Stopped from './Stopped.svelte';

  /** ペインの中のターミナル。シェルの持ち主は端末ホストで、ここは付いて写すだけ（消えても止まらない）。focused は、キーボードの相手か。divided は、分割して並んでいるか。onExit は、シェルが自分で終わったとき。 */
  interface Props {
    task: number;
    pane: number;
    /** このタブだけの、文字の大きさの差（px。`{ zoom: 2 }`）。CLI からは何でも届く */
    data?: unknown;
    focused: boolean;
    divided: boolean;
    onData: (data: unknown) => Promise<void>;
    onExit: () => void;
  }
  let { task, pane, data, focused, divided, onData, onExit }: Props = $props();
  const t = getTranslate();
  const terminals = getTerminals();
  const workspace = getWorkspace();
  const appHost = getHost();
  const settings = getSettings();
  const plugins = getPlugins();
  const attach = getAttach();
  const openLink = getOpenLink();
  const pages = getPages();

  /** 開いてからこれより早く、何も打たないうちに終わったシェルは、起動に失敗したとみなす（ms） */
  const SOON = 5000;

  const { padding } = $derived(settings.config.terminal);
  const zoom = $derived(Math.round(Number((data as { zoom?: unknown } | null | undefined)?.zoom)) || 0);
  const config = $derived({ ...settings.config.terminal, font_size: Math.min(Math.max(settings.config.terminal.font_size + zoom, 6), 48) });
  /** 文字を大きく・小さくする。0 なら、設定の大きさに戻す。失敗は、onData が画面に出す */
  function resize(by: number) {
    const next = by && Math.min(Math.max(config.font_size + by, 6), 48) - settings.config.terminal.font_size;
    if (next !== zoom) void onData(next ? { zoom: next } : null).catch(() => {});
  }

  let panel: HTMLDivElement;
  let host: HTMLDivElement;
  /** シェルが動いていない理由 */
  let stopped = $state.raw<Message | null>(null);
  /** 乗せているリンクの行き先 */
  let link = $state<string | null>(null);
  /** 乗せているリンクの先のページ。設定でオンにしたときだけ、少し待ってから聞く（通り過ぎただけのものは聞かない） */
  let ahead = $state.raw<LinkPreview | null>(null);
  $effect(() => {
    const url = link;
    ahead = null;
    if (!url || !isWeb(url) || !settings.config.browser.link_preview) return;
    let gone = false;
    const timer = setTimeout(() => void pages.port.preview(url).then((found) => gone || (ahead = found), () => {}), 500);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });
  /** クリックしたリンクと、その開き方のメニュー */
  let clicked = $state('');
  let linkMenu: MenuList;
  const linkItems = $derived.by((): MenuItem[] => {
    const outside = settings.config.browser.links === 'outside';
    const one = (label: string, other: boolean): MenuItem => ({ label, icon: other === outside ? 'globe' : 'box-out', onclick: () => void openLink(task, pane, clicked, [], other) });
    return [one(t('link-inside'), outside), one(t('link-outside'), !outside), { label: t('link-copy'), icon: 'copy', onclick: () => appHost.copy(clicked) }];
  });
  /** 今の画面。まだ開いていなければ無い */
  let shown: Screen | undefined;
  /** 今の画面を片付ける */
  let close = () => {};
  let finding = $state(false);
  let findBar = $state<FindBar>();
  let found = $state.raw({ count: 0, index: 0 });
  let menu: ContextMenu;
  /** 打っている間、ポインタを隠している */
  let typing = $state(false);
  /** 文字を選んである */
  let selected = $state(false);
  /** タブの番号。CLI やエージェントに、どのタブかを伝えるときに使う */
  const name = $derived(`${task}.${pane}`);
  const items = $derived<MenuItem[]>([
    ...(selected ? [{ label: t('menu-copy'), icon: 'copy', onclick: () => shown && appHost.copy(shown.selected()) } satisfies MenuItem] : []),
    ...(selected && plugins.agents.length ? [{ label: t('chat-quote'), icon: 'chat', onclick: () => shown && void attach(task, { source: 'terminal', name: t('chat-quote-terminal', { tab: name }), text: shown.selected() }) } satisfies MenuItem] : []),
    { label: t('menu-paste'), icon: 'clipboard', onclick: appHost.paste },
    { label: t('menu-select-all'), icon: 'select', onclick: () => shown?.selectAll() },
    { label: t('menu-find'), icon: 'search', onclick: find },
    { label: t('menu-split-right'), icon: 'split-right', lined: true, onclick: () => appHost.act('split-right') },
    { label: t('menu-split-down'), icon: 'split-down', onclick: () => appHost.act('split-down') },
    ...(divided
      ? ([
          { label: t('menu-pane-zoom'), icon: 'expand', onclick: () => appHost.act('pane-zoom') },
          { label: t('menu-pane-equalize'), icon: 'equalize', onclick: () => appHost.act('pane-equalize') },
        ] satisfies MenuItem[])
      : []),
    { label: t('menu-screen-clear'), icon: 'eraser', lined: true, onclick: () => tidy('clear') },
    { label: t('menu-terminal-reset'), detail: t('terminal-reset-detail'), icon: 'rotate-left', onclick: () => tidy('reset') },
    { label: t('terminal-save'), icon: 'file', lined: true, onclick: () => save() },
    { label: t('terminal-copy-name', { tab: name }), icon: 'hash', onclick: () => appHost.copy(name) },
  ]);
  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  const save = () => void appHost.saveText(t('terminal-save-name', { tab: name }), shown?.text() ?? '').catch(fail);
  /** 画面を消すか、入力の形などを元に戻す */
  const tidy = (how: 'clear' | 'reset') => void terminals.tidy(name, how).catch((e) => (workspace.error = toMessage(e)));

  /** 画面を作ってシェルに付ける。開き直すときも作り直す（前のシェルの、まだ描いていない出力が混ざらないように）。 */
  function open(restart: boolean) {
    close();
    stopped = null;
    link = null;
    finding = false;
    let closed = false;
    let session: TerminalSession | null = null;
    /** 付くまでに打ったもの */
    const typed: [Uint8Array, boolean][] = [];
    const opened = performance.now();
    /** 利用者が打った */
    let used = false;
    const screen = createScreen(host, {
      reading: restart ? 0 : (readings.get(name) ?? 0),
      label: t('terminal-input'),
      config,
      seeThrough: isSeeThrough(settings.config.appearance),
      clipboard: appHost,
      onInput: (data, reply) => {
        used ||= !reply;
        if (session) session.write(data, reply);
        else typed.push([data, reply]);
      },
      onResize: (size) => session?.resize(size),
      onMenu(event) {
        selected = !!shown?.selected();
        menu.open(event);
      },
      links: {
        findFiles: (texts) => terminals.findFiles(task, pane, texts),
        open: (target, at, other) => void openLink(task, pane, target, at, other),
        onClick(target, x, y) {
          if (!isWeb(target) || !settings.config.browser.link_menu) return;
          clicked = target;
          // 離した時に開くと、外を押したとみなされて、すぐに閉じる
          setTimeout(() => linkMenu.openAt(x, y));
        },
        // 並びを逆にする文字と、行を分ける文字（本物の行き先を、画面の外へ押し出せる）は、行き先を偽れるので除く
        onHover: (target) => (link = target?.replace(/[\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]/g, '') ?? null),
      },
      onFound: (count, index) => (found = { count, index }),
    });

    shown = screen;
    close = () => {
      closed = true;
      readings.set(name, screen.reading());
      screen.dispose();
      session?.detach();
    };

    const sink: TerminalSink = {
      redraw(seen, unseen, drawn) {
        if (!closed) screen.redraw(seen, unseen, drawn);
      },
      data(bytes, drawn) {
        if (!closed) screen.data(bytes, drawn);
      },
      exit() {
        if (closed) return;
        // 閉じると、次のタブが前に出てまた終わり、全部のタブが消える。理由の出力も読めない
        if (!used && performance.now() - opened < SOON) stopped = message('terminal-ended');
        else onExit();
      },
      stopped() {
        if (!closed) stopped = message('terminal-ended');
      },
      lost() {
        if (!closed) stopped = message('terminal-lost');
      },
    };
    terminals.open(task, pane, screen.size(), restart, sink).then(
      (joined) => {
        if (closed) return joined.detach();
        session = joined;
        // 付くまでの間に大きさが変わっていることがある
        joined.resize(screen.size());
        typed.forEach((input) => joined.write(...input));
      },
      (e) => {
        if (!closed) stopped = toMessage(e);
      },
    );
    // 開き直したときは、使っていないペインでも向ける（押したボタンにはフォーカスが入らず、ペインが切り替わらない）
    if (focused || restart) screen.focus();
  }

  let mounted = true;
  let replacing = $state(false);
  /** 前のバージョンで開いたシェルを全部止めてから、開く。待つ間に、ほかのタスクに移っていることがある。 */
  async function replace() {
    replacing = true;
    try {
      await terminals.replaceHost();
      if (mounted) open(true);
    } catch (e) {
      stopped = toMessage(e);
    }
    replacing = false;
  }

  // ほかのペインを閉じた・選んだときも、使うペインに付いていく。もうこの中にあるなら奪わない（検索欄を押して選んだとき）
  $effect(() => {
    if (focused && !panel.contains(document.activeElement)) shown?.focus();
  });

  $effect(() => {
    // 画面がまだ無くても読む。読まないと、変わったときに呼ばれない
    const now = config;
    shown?.configure(now);
  });

  $effect(() => {
    // 入力欄がまだ無くても引く。引かないと、開いたままで言語を変えたときに呼ばれない
    const label = t('terminal-input');
    host.querySelector('textarea')?.setAttribute('aria-label', label);
  });

  const themed = $derived(themeCss(settings.config, plugins.all));
  const seeThrough = $derived(isSeeThrough(settings.config.appearance));
  $effect(() => {
    void themed;
    void seeThrough;
    shown?.recolor(seeThrough);
  });

  /** 検索の欄を開く。もう開いていれば、打ち直せるようにする */
  function find() {
    if (finding) findBar?.focus();
    else finding = true;
  }

  function endFind() {
    finding = false;
    shown?.find('', 'older', { caseSensitive: false, regex: false });
    found = { count: 0, index: 0 };
    shown?.focus();
  }

  onMount(() => {
    open(false);
    // 落ちた所がこの画面の上のときだけ（ダイアログを出している間は、ダイアログの上）
    const stopDrops = appHost.onDrop((paths, x, y) => {
      if (!host.contains(elementAt(settings, x, y))) return;
      const target = shown;
      void appHost.keepFiles(paths).then((kept) => {
        // ファイルでないもの（文字やリンク）を落としたときも、パスが空で届く。空の貼り付けは送らない
        const text = droppedText(kept);
        if (!text || target !== shown) return;
        shown?.focus();
        shown?.paste(text);
      });
    });
    const stopMenu = appHost.onMenu((command) => {
      if (!focused || document.querySelector('dialog[open]')) return;
      if (command === 'find') find();
      else if (command === 'screen-clear') tidy('clear');
      else if (command === 'terminal-reset') tidy('reset');
      else if (command === 'zoom-in') resize(1);
      else if (command === 'zoom-out') resize(-1);
      else if (command === 'zoom-reset') resize(0);
    });
    return () => {
      stopMenu();
      stopDrops();
      mounted = false;
      close();
    };
  });
</script>

<!-- ダイアログを出している間に使うペインが替わると、閉じたときに、フォーカスの戻る所が無い -->
<svelte:document onclosecapture={({ target }) => focused && ((target as Node).contains(document.activeElement) || document.activeElement === document.body) && shown?.focus()} />

<!-- 下は、1 行に足りない高さの余りが余白になる -->
<div class="panel" bind:this={panel} style:padding="{padding}px {padding}px 0">
  {#if stopped}<Stopped reason={stopped} onReopen={() => open(true)} onReplace={replace} {replacing} />{/if}
  <ContextMenu bind:this={menu} label={t('terminal-menu')} {items}><div class={['screen', { typing }]} role="presentation" bind:this={host} onkeydowncapture={() => (typing = settings.config.terminal.hide_pointer)} onpointermovecapture={() => (typing = false)}></div></ContextMenu>
  {#if finding}<FindBar bind:this={findBar} {t} label={t('find-label')} {found} options onFind={(text, direction, options) => shown?.find(text, direction, options)} onClose={endFind} />{/if}
  {#if ahead}<div class="ahead"><LinkCard page={ahead} /></div>{/if}
  {#if link}<div class="link">{t('terminal-link', { link })}</div>{/if}
  <MenuList bind:this={linkMenu} id="link-{task}-{pane}" label={t('link-menu')} items={linkItems} />
</div>

<style>
  .panel {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  /* 色は xterm.js の画面に使う（screen.ts）。背景は、塗らずに、線の無い枠の色として渡す（透かすとき、下と二重に塗らないように） */
  .screen {
    flex: 1;
    min-height: 0;
    border-color: var(--panel);
    color: var(--fg);
  }

  .typing,
  .typing :global(*) {
    cursor: none;
  }

  /* 変換中の文字（xterm.js の既定は黒地に白）と、その右へずらした文字（composition.ts） */
  .screen :global(.composition-view) {
    /* xterm.js が、1 行の高さで切る。文節の太い下線がはみ出す分だけ、広げる */
    padding-bottom: 2px;
    background: var(--panel) content-box;
    color: var(--fg);
    text-decoration: underline;
    text-underline-offset: 2px;
    /* 既定の nowrap は、端の空白を詰める */
    white-space: pre;
  }

  /* xterm.js の、もう使われていない下敷き。黒く塗ってあり、スクロールバーもあるので、透かすと見えてしまう */
  .screen :global(.xterm-viewport) {
    visibility: hidden;
  }

  .screen :global(.composition-tail) {
    position: absolute;
    z-index: 1;
    /* 背景を透かしていると、ずらす前の文字が下に見える */
    background: var(--panel);
  }

  .screen :global(.composition-tail[hidden]) {
    display: none;
  }

  .screen :global(.clause) {
    background: color-mix(in srgb, currentcolor 14%, transparent);
    text-decoration: underline 2px;
  }

  /* 行き先の上 */
  .ahead {
    position: absolute;
    inset: auto auto 32px var(--space-2);
    z-index: 3;
    max-width: calc(100% - 2 * var(--space-2));
    pointer-events: none;
  }

  /* ブラウザと同じ、左下の隅 */
  .link {
    position: absolute;
    bottom: var(--space-1);
    left: var(--space-1);
    /* xterm.js の透明な canvas（z-index: 2）より上 */
    z-index: 3;
    overflow: hidden;
    box-sizing: border-box;
    max-width: calc(100% - 2 * var(--space-1));
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    background: var(--raised);
    color: var(--fg);
    font-size: var(--text-s);
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }
</style>
