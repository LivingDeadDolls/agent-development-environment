<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getFormat, getHost, getLayouts, getPages, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { MessageCall } from '../../domain/messages.gen.ts';
  import { lookOf, nextZoom, notesIn, profileOf, shownAddress, type Box, type Look, type Picture } from '../../domain/page.ts';
  import type { Recipient } from '../../domain/review.ts';
  import type { PageAct } from '../../ports/pages.ts';
  import Asking from './Asking.svelte';
  import Corner from './Corner.svelte';
  import Downloads from './Downloads.svelte';
  import Find from './Find.svelte';
  import Give from './Give.svelte';
  import History from './History.svelte';
  import More from './More.svelte';
  import Picker from './Picker.svelte';
  import { record, type Recording } from './recording.ts';
  import SizeDialog from './SizeDialog.svelte';
  import Start from './Start.svelte';
  import Toolbar from './Toolbar.svelte';

  /** 画像に書き込む画面は、使うときに読み込む */
  const loadSketch = () => import('./Sketch.svelte');

  /**
   * アプリの中のブラウザー。ページは、画面の下に敷いてある WebKit のもので、ここは穴（.hole）を開けて見せる。
   * ページは、ほかのタブに移っても動き続ける（隠れている間は休む）。ここも残るので（shown が false）、撮った画像や書きかけは消えない。
   */
  let { task, pane, data, focused, shown }: { task: number; pane: number; data: unknown; focused: boolean; shown: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const pages = getPages();
  const workspace = getWorkspace();
  const host = getHost();
  const settings = getSettings();
  const layouts = getLayouts();
  const tab = $derived(`${task}.${pane}`);
  const page = $derived(pages.of(tab, data));
  /** page は、ほかのページのことが届いても替わるので、見張るときは、これを使う */
  const url = $derived(page.url);
  const asked = $derived(!!page.asking);
  const notes = $derived(notesIn(data));
  const saved = $derived(lookOf(data));
  /** 端をつかんで、大きさを変えている途中 */
  let sizing = $state.raw<[number, number] | null>(null);
  const look = $derived<Look>(sizing ? { ...saved, size: sizing } : saved);
  /** 穴の幅（画面の px） */
  let width = $state(0);
  /** 画面の 1px（拡大していないとき）が、画面の何 px か。画面を拡大しても、ページの大きさは変わらない */
  const natural = $derived(100 / settings.config.appearance.zoom);
  /** ページの 1px が、画面の何 px か */
  const scale = $derived(look.size ? width / look.size[0] : (page.zoom / 100) * natural);
  let finding = $state(false);
  let find = $state<Find>();
  let asksSize = $state(false);
  let looksBack = $state(false);
  const profile = $derived(profileOf(data));
  const profileName = $derived(profile === 'private' ? t('page-private') : (settings.config.browser.profiles[profile] ?? ''));
  let recording = $state.raw<Recording | null>(null);
  /** 要素を選んでいるか、撮った画像に書き込んでいる途中 */
  let doing = $state<'pick' | 'sketch' | null>(null);
  /** 撮って、まだ渡していない画像 */
  let picture = $state.raw<Picture | null>(null);

  let root: HTMLDivElement;
  let toolbar: Toolbar;
  let hole = $state<HTMLDivElement>();

  /** できたら true */
  const attempt = (act: Promise<unknown>): Promise<boolean> =>
    act.then(
      () => true,
      (e) => {
        workspace.error = toMessage(e);
        return false;
      },
    );
  function go(typed: string) {
    void attempt(pages.port.go(tab, typed));
    enter();
  }
  function act(what: PageAct, fresh = false) {
    void attempt(pages.port.act(tab, what, fresh));
    enter();
  }

  const answer = (yes: boolean, text: string, always: boolean) => attempt(pages.port.answer(tab, page.asking!.turn, yes, text, always));
  /** 別のプロファイルの、新しいタブで開く */
  const openIn = (profile: string) => attempt(pages.port.open(task, page.url, null, profile).then(host.showTab));
  /** 録り始めるか、終えて、置いた場所を写す */
  async function toggleRecording() {
    const now = recording;
    recording = null;
    if (now) await attempt(now.stop().then(pages.port.keepRecording).then((file) => (recorded = file)));
    else await attempt(record(() => pages.port.frame(tab)).then((started) => (recording = started)));
  }
  /** 録り終えて、置いた場所 */
  let recorded = $state<string | null>(null);
  // タブを閉じても、録った分は残す
  onMount(() => () => void recording?.stop().then(pages.port.keepRecording));
  /** メモの書きかけ。ページが確認を出したり、ほかへ移ったりしても残る */
  let draft = $state('');
  // 隠れたタブのダイアログやメニューは、見えないまま、ほかの操作を止めてしまう
  $effect(() => {
    if (shown) return;
    asksSize = looksBack = false;
    root.querySelectorAll<HTMLElement>(':popover-open').forEach((one) => one.hidePopover());
  });

  const resize = (size: Look['size'], mobile = look.mobile) => attempt(pages.port.size(tab, size?.join('x') ?? 'full', mobile));
  const zoom = (step: 'in' | 'out' | 'reset') => void attempt(pages.port.zoom(tab, step === 'reset' ? 100 : nextZoom(page.zoom, step === 'in')));
  function seek() {
    finding = true;
    find?.focus();
  }
  /** 同じページを、もう 1 つのタブで開く */
  const duplicate = () =>
    // どこにも残さないタブの URL は、並びに書かない
    page.private ? openIn('private') : attempt(
      layouts.addGroup(task, { kind: 'browser', data: { url: page.url, title: page.title, look: saved, profile } }).then(({ groups, active }) => host.showTab(`${task}.${groups.find(({ id }) => id === active)!.focused}`)),
    );
  const shoot = (area: Box | null = null) =>
    attempt(
      pages.port.shoot(tab, area).then((taken) => {
        picture = taken;
        doing = null;
      }),
    );
  /** メモと画像を渡す。渡したものは消える（メモは、外からの変更として届く） */
  async function give(to: Recipient, text: string) {
    const given = await attempt(pages.port.give(tab, to, text, picture?.file ?? null));
    if (given) picture = null;
    return given;
  }

  /** キーボードを、ページに渡す。画面の欄（検索欄など）で打っている途中なら、奪わない。 */
  function enter() {
    const at = document.activeElement;
    const resting = !at || at === document.body || at === root.closest('[data-pane]');
    if (hole && focused && !pages.covered && !asked && !doing && !finding && resting) pages.port.focus(tab);
  }

  $effect(() => {
    if (hole) return pages.open(hole, () => ({ task, pane, url: page.url }));
  });
  // 使うペインになったとき、ページが出たとき、ダイアログを閉じたとき、ページが聞いたことに答えたとき
  $effect(() => {
    if (!hole || !focused || pages.covered || asked || doing || finding) return;
    // 外からの操作で替わったときは、打っていた欄にフォーカスが戻る（TabArea の reload）。その後で決める
    const timer = setTimeout(enter);
    return () => {
      clearTimeout(timer);
      pages.port.focus(null);
    };
  });
  // 何も開いていないタブでは、すぐに打てるように
  $effect(() => {
    if (focused && !url && !pages.covered) toolbar.edit();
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
      else if (command === 'page-pick' && hole) doing = doing === 'pick' ? null : 'pick';
      else if (command === 'find' && hole) seek();
      else if (command === 'page-zoom-in') zoom('in');
      else if (command === 'page-zoom-out') zoom('out');
      else if (command === 'page-zoom-reset') zoom('reset');
      else if (command === 'page-devtools') act('devtools');
      else if (command === 'page-history') looksBack = true;
      else if (command === 'page-reload') act('reload');
      else if (command === 'page-back') act('back');
      else if (command === 'page-forward') act('forward');
    }),
  );
</script>

<div class="browser" bind:this={root}>
  <Toolbar bind:this={toolbar} {page} onGo={go} onAct={act} onLeave={enter} picking={hole && !asked ? doing === 'pick' : null} onPick={() => (doing = doing === 'pick' ? null : 'pick')} onShoot={() => void shoot()}>
    {#snippet chips()}
      <!-- 変えてあることに気づけるように出し、押すと戻す -->
      {#if look.size}<Button label={look.size.join(' × ')} size="small" data-tooltip={t('page-size-reset')} onclick={() => void resize(null, false)} />{/if}
      {#if profileName}<span class="profile" data-tooltip={t('page-profile')}>{profileName}</span>{/if}
      {#if recording}<Button label={t('page-record-stop')} icon="record" size="small" onclick={() => void toggleRecording()} />{/if}
      {#if page.sound && !page.muted}<IconButton icon="speaker" label={t('page-mute')} onclick={() => act('mute')} />{:else if page.muted}<IconButton icon="speaker-off" label={t('page-unmute')} onclick={() => act('unmute')} />{/if}
      {#if !look.size && page.zoom !== 100}<Button label={t('page-zoom-now', { zoom: page.zoom })} size="small" data-tooltip={t('page-zoom-reset')} onclick={() => zoom('reset')} />{/if}
    {/snippet}
    {#snippet more()}
      <Downloads />
      <More
        {page}
        look={saved}
        onAct={act}
        onFind={seek}
        onZoom={zoom}
        onSize={(size, mobile) => void resize(size, mobile)}
        onSizeDialog={() => (asksSize = true)}
        onScheme={(scheme) => void attempt(pages.port.scheme(tab, scheme))}
        onCopy={() => void duplicate()}
        {profile}
        onProfile={(id) => void openIn(id)}
        onHistory={() => (looksBack = true)}
        recording={!!recording}
        onRecord={() => void toggleRecording()}
      />
    {/snippet}
  </Toolbar>
  {#if page.problem}
    <div class="message painted" role="alert">
      <p>{format(page.problem.key, page.problem.args)}</p>
      <Button label={t('browser-reload')} icon="reload" onclick={() => act('reload')} />
      <!-- 自分で作った証明書の開発サーバーなど -->
      {#if page.problem.key === ('browser-problem-certificate' satisfies MessageCall[0])}<Button label={t('page-trust')} onclick={() => act('trust')} />{/if}
    </div>
  {:else if page.apart}
    <div class="message painted">
      <p>{t('page-apart-now')}</p>
      <Button label={t('page-together')} onclick={() => act('together')} />
    </div>
  {:else if page.url}
    <div class="stage">
      <div class={['hole', { sized: look.size }]} style:--w={(look.size?.[0] ?? 0) * natural} style:--h={(look.size?.[1] ?? 0) * natural} role="presentation" bind:this={hole} bind:clientWidth={width}>
        {#if look.size}
          <Corner
            size={look.size}
            {scale}
            onSize={(size, done) => {
              sizing = size;
              if (done) void resize(size).then(() => (sizing = null));
            }}
          />
        {/if}
        <!-- ページの中の場所に出すものは、穴の中に置く（大きさを決めた画面は、真ん中にある） -->
        {#if pages.acted?.tab === tab && pages.acted.at}<span class="hand" style:left="{pages.acted.at[0] * scale}px" style:top="{pages.acted.at[1] * scale}px"></span>{/if}
        {#if doing === 'pick'}
          <Picker {tab} {notes} {scale} {shown} bind:draft onAdd={(target, text, kind) => attempt(pages.port.note(tab, target, text, kind))} onArea={(area) => void shoot(area)} onClose={() => (doing = null)} />
        {/if}
      </div>
      {#if finding}<Find bind:this={find} {tab} onClose={() => (finding = false)} />{/if}
      {#if pages.acted?.tab === tab}<p class="acting" role="status">{t('page-acting')}</p>{/if}
      {#if pages.hovered?.tab === tab && !doing}<p class="link">{shownAddress(pages.hovered.link)}</p>{/if}
      {#if page.asking}
        <!-- 同じものの間は、作り直さない（打っている途中のものが消える） -->
        {#key page.asking.turn}<Asking asking={page.asking} focused={focused && doing !== 'sketch'} onAnswer={answer} />{/key}
      {/if}
    </div>
    {#if asksSize}<SizeDialog look={saved} onSize={(width, height, mobile) => pages.port.size(tab, `${width}x${height}`, mobile)} onClose={() => (asksSize = false)} />{/if}
  {:else}
    <Start {task} {shown} onGo={go} />
  {/if}
  {#if recorded}
    <div class="recorded painted" role="status">
      <span>{t('page-recorded')}</span>
      <Button label={t('file-copy-path')} size="small" onclick={() => host.copy(recorded!)} />
      <IconButton icon="close" size={12} label={t('dialog-close')} onclick={() => (recorded = null)} />
    </div>
  {/if}
  {#if notes.length || picture}
    <Give {tab} {task} {notes} {picture} onRemove={(note) => void attempt(pages.port.unnote(tab, note))} onSketch={() => (doing = 'sketch')} onDrop={() => (picture = null)} onGive={give} />
  {/if}
  {#if doing === 'sketch' && picture}
    <!-- ページで何が起きても、書き込んだものが消えないように、ページの外に置く -->
    {#await loadSketch() then { default: Sketch }}
      <Sketch
        url={picture.url}
        onClose={() => (doing = null)}
        onDone={(png) =>
          void attempt(
            pages.port.keepPicture(png).then((kept) => {
              picture = kept;
              doing = null;
            }),
          )}
      />
    {/await}
  {/if}
  {#if looksBack}<History onGo={go} onClose={() => (looksBack = false)} />{/if}
</div>

<style>
  .browser {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .stage {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    container-type: size;
  }

  /* 何も塗らない。下に敷いたページが見える */
  .hole {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .profile {
    flex: none;
    max-width: 120px;
    overflow: hidden;
    padding: 2px var(--space-2);
    border-radius: var(--radius-s);
    background: var(--raised);
    color: var(--muted);
    font-size: var(--text-s);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .recorded {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-3);
    border-block-start: 1px solid var(--line);
    background: var(--panel-veil);
    font-size: var(--text-m);
  }

  .recorded span {
    flex: 1;
  }

  /* 乗せたリンクの行き先。ページの上に出すので、何も受け取らない */
  .link {
    position: absolute;
    inset-block-end: 0;
    inset-inline-start: 0;
    max-width: 70%;
    overflow: hidden;
    margin: 0;
    padding: 2px var(--space-2);
    border-start-end-radius: var(--radius-s);
    background: var(--raised);
    color: var(--muted);
    font-size: var(--text-s);
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }

  /* エージェントが操作した所 */
  .hand {
    position: absolute;
    width: 20px;
    height: 20px;
    transform: translate(-50%, -50%);
    border: 2px solid var(--focus);
    border-radius: 50%;
    background: color-mix(in srgb, var(--focus) 25%, transparent);
    pointer-events: none;
  }

  .acting {
    position: absolute;
    /* リンクの行き先（.link）の上 */
    inset-block-end: 28px;
    inset-inline-start: var(--space-2);
    padding: 2px var(--space-2);
    border-radius: var(--radius-s);
    background: var(--focus);
    color: var(--on-accent);
    font-size: var(--text-s);
    pointer-events: none;
  }

  /* 決めた大きさの画面。入りきらなければ、形を保って縮める。まわりは塗る（穴の中は塗れないので、影で） */
  .sized {
    flex: none;
    width: min(calc(100cqw - 2 * var(--space-4)), calc(var(--w) * 1px), calc((100cqh - 2 * var(--space-4)) * var(--w) / var(--h)));
    aspect-ratio: var(--w) / var(--h);
    margin: auto;
    box-shadow: 0 0 0 200vmax var(--bg);
  }

  /* 使っていないペインの、暗くする分（PaneView の 0.6 と同じ濃さ）。ページは画面の外にあるので、上から重ねる */
  :global(.idle) .hole {
    background: color-mix(in srgb, var(--panel) 40%, transparent);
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
