import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { WebglAddon } from '@xterm/addon-webgl';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import type { TerminalConfig } from '../../domain/config.ts';
import { pastedText, replacedKey } from '../../domain/terminal-input.ts';
import { trimIndent } from '../../domain/trim-indent.ts';
import type { HostPort } from '../../ports/host.ts';
import type { TerminalSink, TerminalSize } from '../../ports/terminal.ts';
import { installComposition } from './composition.ts';
import { installLinks, type LinkActions } from './links.ts';
import { speedUpSearch } from './search.ts';

/** 端末の画面。xterm.js を知っているのはこのファイルだけ。 */
export interface Screen extends Omit<TerminalSink, 'exit' | 'lost'> {
  size(): TerminalSize;
  /** 貼り付けとして打ち込む */
  paste(text: string): void;
  focus(): void;
  /** 出力の中を探し、見つかった所に移る。older は上（古いほう）へ、newer は下へ。空文字なら、印を消す */
  find(text: string, direction: 'older' | 'newer'): void;
  /** 設定が変わった */
  configure(config: TerminalConfig): void;
  dispose(): void;
}

interface Options {
  /** 読み上げの名前 */
  label: string;
  config: TerminalConfig;
  clipboard: Pick<HostPort, 'copy' | 'paste'>;
  /** 利用者が打った・貼った・マウスで操作したもの */
  onInput(data: Uint8Array, reply: boolean): void;
  onResize(size: TerminalSize): void;
  links: LinkActions;
  /** 見つかった数と、今いる所（上から 1、2…。多すぎて数えないときは 0） */
  onFound(count: number, index: number): void;
}

/** 出力を読んで、xterm.js が自動で返すもの（端末への問い合わせの答えと、フォーカスの通知） */
const REPLY = /^\x1b(?:\[[?>]?[\d;]*\$?[cnRyIO]|[\]P].)/;

/** 描き直しの出力に入っている、端末の大きさが変わった印（`ESC ] 7999 ; 桁 ; 行 BEL`。crates/terminal/src/history.rs と同じ） */
const RESIZED = 7999;
/** 印として受け取る桁と行の上限。中のプログラムも同じものを出力できるので、大きすぎる画面を作らせない */
const LARGEST = 1000;
/** 描画を失ったときに、すぐ作り直してよい間隔（ms）。見えている画面だけで上限を超えていると、作り直すたびにほかの画面が失われる */
const RETRY = 10_000;

// shortcut: 日本語の大きさは Menlo の幅に合わせてある（app.css の Terminal CJK）。幅の違うフォントでは、日本語の字間が変わる
const fonts = ({ font, font_size, line_height }: TerminalConfig) => ({ fontFamily: `${font && `'${font}', `}Menlo, 'Terminal CJK', monospace`, fontSize: font_size, lineHeight: line_height });
/** 描画を作り直さずに変えられるもの。遡れる行が 0 だと、xterm.js は、幅を狭めたときに最後の行を見せない */
const options = ({ option_as_alt, cursor, cursor_blink, scrollback }: TerminalConfig) => ({ macOptionIsMeta: option_as_alt, cursorStyle: cursor, cursorBlink: cursor_blink, scrollback: Math.max(scrollback, 1) });

/** 描いた文字の絵は、同じ見た目の画面どうしで 1 枚の表を分け合う */
const drawing = new Set<WebglAddon>();
/**
 * 表がいっぱいになって詰め直されると、前の場所を指したままの文字が、別の文字に化ける。表を空にして描き直す。
 * 1 つずつ間を空けて行うと、先に描き直した画面がまた化けるので、全部を一度に行う。
 * shortcut: https://github.com/xtermjs/xterm.js/pull/5883 が入った版にしたら消す
 */
let clearing = 0;
const clearDrawn = () => (clearing ||= window.setTimeout(() => ((clearing = 0), drawing.forEach((webgl) => webgl.clearTextureAtlas()))));

/** 要素いっぱいに広がる画面を作る。文字と背景は要素の色に合わせる。 */
export function createScreen(host: HTMLElement, { label, config, clipboard, onInput, onResize, links, onFound }: Options): Screen {
  Terminal.strings.promptLabel = label;
  const theme = () => {
    const { backgroundColor: background, color } = getComputedStyle(host);
    // 選んだ範囲とカーソルの下の文字の既定の色は、暗い背景用。明るい背景では見えない
    const selectionBackground = color.replace(/^rgb\((.+)\)$/, 'rgba($1, 0.3)');
    return { background, foreground: color, cursor: color, cursorAccent: background, selectionBackground };
  };
  const dark = matchMedia('(prefers-color-scheme: dark)');
  // 多くの CLI の色は暗い背景が前提で、明るい背景では白や黄が読めない。明るいときだけ、読める濃さまで寄せる
  const contrast = () => (dark.matches ? 1 : 4.5);
  const term = new Terminal({
    ...fonts(config),
    ...options(config),
    rightClickSelectsWord: false,
    theme: theme(),
    minimumContrastRatio: contrast(),
    // 検索の印（decoration）と、文字の幅の表に要る
    allowProposedApi: true,
    // 幅が決まっていない文字（①など）を、1 ますに収める。隣の文字に重なって読めない
    rescaleOverlappingGlyphs: true,
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  // 絵文字を 2 ますで数える。既定の古い表では 1 ますで、シェルや macOS の数え方とずれる
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = '11';
  // 罫線とブロック文字がすき間なくつながり、大量の出力も速い。使えない・途中で失われたら、標準の描画に戻る
  const accelerate = () => {
    try {
      const webgl = new WebglAddon();
      webgl.onContextLoss(() => webgl.dispose());
      webgl.onRemoveTextureAtlasCanvas(clearDrawn);
      evenCellWidth(term);
      term.loadAddon(webgl);
      drawing.add(webgl);
      return webgl;
    } catch (e) {
      reportError(e);
      return null;
    }
  };
  // 画面に付けるより先に読み込む。後にすると、xterm.js が標準の描画を先に作り、そのたびに WebKit のメモリが増える
  let webgl = accelerate();
  term.open(host);
  installLinks(term, links);
  const stopComposition = installComposition(term);
  const search = new SearchAddon();
  term.loadAddon(search);
  speedUpSearch(search);
  search.onDidChangeResults(({ resultCount, resultIndex }) => onFound(resultCount, resultIndex + 1));
  term.attachCustomKeyEventHandler((event) => {
    // 変換中に ⌘ だけを押すと、xterm.js は途中の文字を送り、確定したときにもう一度送る
    if (event.key === 'Meta') return false;
    const scroll = event.metaKey && { Home: () => term.scrollToTop(), End: () => term.scrollToBottom(), PageUp: () => term.scrollPages(-1), PageDown: () => term.scrollPages(1) }[event.key];
    if (scroll) {
      event.preventDefault();
      if (event.type === 'keydown') scroll();
      return false;
    }
    // ⌘ を押しながらの Enter は、メニューのもの。xterm.js に渡すと、Enter として送り、メニューに届かなくなる
    if (event.metaKey && event.key === 'Enter') return false;
    // ダイアログを Esc で閉じると、WebKit は続きの keypress を、フォーカスの戻った先（ここ）に送る。
    // 渡すと Esc が送られ、中のエージェントが中断と受け取る。ふつうの Esc は keydown で送るので、こちらは要らない
    if (event.type === 'keypress' && event.key === 'Escape') return false;
    // 変換を確定する Enter は、そのまま渡す（WebKit では、isComposing が先に false になり、keyCode の 229 だけが残る）
    if (event.isComposing || event.keyCode === 229) return true;
    const sent = replacedKey(event, config);
    if (sent === null) return true;
    // 止めないと、入力欄に改行などが入り、変換の位置がずれる
    event.preventDefault();
    if (event.type === 'keydown') term.input(sent);
    return false;
  });
  /** まだ送っていない、ホイールの動き（px） */
  let wheel = 0;
  // 遡れる出力の無い全画面のプログラム（less など）には、動いた行の数だけ矢印を送る。xterm.js は、いくつ動いても 1 つしか送らない
  term.attachCustomWheelEventHandler((event) => {
    if (term.buffer.active.type !== 'alternate' || term.modes.mouseTrackingMode !== 'none' || event.shiftKey || !event.deltaY) return true;
    event.preventDefault();
    if (Math.sign(wheel) !== Math.sign(event.deltaY)) wheel = 0;
    wheel += event.deltaY;
    const height = term.element!.querySelector('.xterm-screen')!.clientHeight / term.rows;
    const lines = Math.trunc(wheel / height);
    wheel -= lines * height;
    if (lines) term.input(`\x1b${term.modes.applicationCursorKeysMode ? 'O' : '['}${lines < 0 ? 'A' : 'B'}`.repeat(Math.abs(lines)));
    return false;
  });
  /** 描画を終わらせて、WebGL を手放す。使えるのは同時に十数個まで。放っておくと、見えている画面の分が先に失われる */
  const release = (end: () => void) => {
    const contexts = [...host.querySelectorAll('canvas')].map((canvas) => canvas.getContext('webgl2'));
    if (webgl) drawing.delete(webgl);
    end();
    contexts.forEach((context) => context?.getExtension('WEBGL_lose_context')?.loseContext());
  };
  /** 描画を作ったときの、画素の比。画面の拡大率でも変わる */
  let ratio = devicePixelRatio;
  /** 描画を作り直す。WebGL を付けたまま字間を変えると、描画が止まる */
  const rebuild = (font: ReturnType<typeof fonts>) => {
    release(() => webgl?.dispose());
    term.options = { letterSpacing: 0, ...font };
    webgl = accelerate();
    ratio = devicePixelRatio;
  };
  // WebKit は、手放した WebGL も数に残していて、増えると、見えている画面のものまで捨てる。xterm.js に任せると、3 秒真っ白の後、標準の描画になる
  let lost = -RETRY;
  let restoring = 0;
  const restore = () => {
    if (performance.now() - lost < RETRY) return;
    lost = performance.now();
    // 描画のプロセスごと落ちたとき（スリープの後など）は、新しいものができるまで作れない
    const attempt = (left: number) => {
      rebuild(fonts(config));
      if (!webgl && left) restoring = window.setTimeout(attempt, 1000, left - 1);
    };
    clearTimeout(restoring);
    restoring = window.setTimeout(attempt, 100, 5);
  };
  host.addEventListener('webglcontextlost', restore, true);
  fit.fit();

  /** もう答えてある出力を描いている。もう一度答えると、プロンプトに打たれてしまう */
  let replaying = false;
  /** 描き直しの最初にある、大きさの印の合言葉。違うものは、中のプログラムが出したもの（何百回も大きさを変えさせて、画面を固められる） */
  let key: string | undefined;
  /** 描き終えていない描き直しの数。最初の 1 つは、付いたときに必ず届く */
  let redraws = 1;
  let first = true;
  /**
   * 描き直しの間に打った・貼ったもの。終わってから順に送る。端末のモードが戻る前に貼ると、
   * 複数行がまとまりとして送られず、途中の改行で実行されてしまう
   */
  const held: (() => void)[] = [];
  term.onData((data) => {
    const reply = REPLY.test(data);
    if (reply && replaying) return;
    const send = () => onInput(new TextEncoder().encode(data), reply);
    if (redraws && !reply) held.push(send);
    else send();
  });
  const paste = (event: ClipboardEvent) => {
    event.preventDefault();
    event.stopPropagation();
    // 文字が無くても送る（画像だけを貼ったとき、空の貼り付けを合図にクリップボードの画像を読む CLI がある）
    const text = pastedText(event.clipboardData?.getData('text/plain') ?? '');
    if (redraws) held.push(() => term.paste(text));
    else term.paste(text);
  };
  // 右クリックは xterm.js に渡さない。選んだ文字を入力欄に入れるので、次の日本語の変換が、その文字数だけ欠ける
  const noMenu = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
    if (config.paste_on_right_click) pasteByMouse();
  };
  /** 中のプログラムがマウスを使っている間は、任せる */
  const pasteByMouse = () => {
    if (term.modes.mouseTrackingMode !== 'none') return;
    term.focus();
    clipboard.paste();
  };
  /** 四角く選んでいる（Option を押しながらのドラッグ）。どの行も同じ桁から始まる */
  let rectangle = false;
  const selected = () => (config.trim_indent_on_copy ? trimIndent(term.getSelection(), rectangle ? 0 : (term.getSelectionPosition()?.start.x ?? 0)) : term.getSelection());
  const copy = (event: ClipboardEvent) => {
    if (!config.trim_indent_on_copy || !term.hasSelection()) return;
    event.preventDefault();
    event.stopPropagation();
    event.clipboardData?.setData('text/plain', selected());
  };
  const mouseup = ({ button }: MouseEvent) => {
    if (button === 1 && config.paste_on_middle_click) pasteByMouse();
  };
  const copySelected = ({ button, altKey, shiftKey }: MouseEvent) => {
    if (button !== 0) return;
    // 中のプログラムがマウスを使っている間は、Option を押しながらのドラッグで選ぶ（四角ではない）。ほかに選ぶ方法が無い
    const taken = term.modes.mouseTrackingMode !== 'none';
    term.options.macOptionClickForcesSelection = taken;
    // 押しただけでカーソルへ矢印を送る動きも、一緒に起きてしまう
    term.options.altClickMovesCursor = !taken;
    if (!shiftKey) rectangle = altKey && !taken;
    if (!config.copy_on_select) return;
    // 選び終わるのは、xterm.js が離したことを受け取った後
    addEventListener('mouseup', () => setTimeout(() => term.hasSelection() && clipboard.copy(selected())), { once: true });
  };
  // 画面を押したら、検索の印を消す。残すと、出力のたびに探し直して、自分で選んだ範囲が見つかった所に置き換わる。
  // 空の出力は、もう仕掛けてある探し直し（出力の 200 ミリ秒後）を取り消すため
  const endMarks = () => {
    search.clearDecorations();
    term.write('');
  };
  // xterm.js より先に受け取る
  host.addEventListener('paste', paste, true);
  host.addEventListener('contextmenu', noMenu, true);
  host.addEventListener('mousedown', endMarks, true);
  host.addEventListener('mousedown', copySelected, true);
  host.addEventListener('mouseup', mouseup, true);
  host.addEventListener('copy', copy, true);
  // 古い形式のマウスの通知。1 文字が 1 バイト
  term.onBinary((data) => onInput(Uint8Array.from(data, (c) => c.charCodeAt(0)), false));

  /** 描き直しの間、端末は、その出力をしたときの大きさにしておく。違う幅で描くと、幅いっぱいに書いて消すものが消し残る */
  const redrawing = () => redraws > 0 && !first;
  /** 要素に合わせた大きさ */
  let fitted: TerminalSize = { cols: term.cols, rows: term.rows };
  /** 前に合わせたときの、一番上の行の番号と、折り返しの先頭から何文字目か。窓の端のドラッグでは何度も合わせるので、切り捨てをためない */
  let kept: { at: number; inside: number } | undefined;
  /** さかのぼって読んでいる途中で大きさを変えても、一番上の行を見失わない（折り返しが変わると、行の番号がずれる）。 */
  const keepReading = (resize: () => void) => {
    const { cols, rows } = term;
    const { viewportY, baseY } = term.buffer.active;
    /** 出力の行（折り返しは数えない）で、カーソルの行から `back` 行さかのぼった所。xterm.js の印（marker）は、遡れる行がいっぱいだとずれる */
    const find = (stop: (y: number, back: number) => boolean) => {
      const { active } = term.buffer;
      let y = active.baseY + active.cursorY;
      for (let back = 0; y > 0; y--) if (!active.getLine(y)?.isWrapped && stop(y, back++)) break;
      return y;
    };
    let lines = 0;
    const line = find((y, back) => ((lines = back), y <= viewportY));
    /** 折り返しの先頭から、何文字目を読んでいるか */
    const inside = kept?.at === viewportY ? kept.inside : (viewportY - line) * cols;
    resize();
    if (viewportY >= baseY || (term.cols === cols && term.rows === rows)) return;
    // 公開の scrollToLine は、まだ古い高さから動かすので、ずれる
    const { _viewport: viewport } = (term as unknown as { _core: { _viewport: { _sync(): void; scrollToLine(line: number, now: boolean): void } } })._core;
    viewport._sync();
    kept = { at: find((_, back) => back === lines) + Math.floor(inside / term.cols), inside };
    viewport.scrollToLine(kept.at, true);
  };
  const refit = () => {
    if (redrawing()) return;
    if (devicePixelRatio !== ratio) rebuild(fonts(config));
    keepReading(() => fit.fit());
    fitted = { cols: term.cols, rows: term.rows };
  };
  term.parser.registerOscHandler(RESIZED, (data) => {
    const [cols, rows] = data.split(';').map(Number);
    if (redrawing() && key && data.endsWith(`;${key}`) && cols > 0 && rows > 0 && cols <= LARGEST && rows <= LARGEST) term.resize(cols, rows);
    return true;
  });
  // 引数を直してから、xterm.js に任せる。公開の registerCsiHandler は写ししか渡さないので、内部の口を使う
  const { _core: core } = term as unknown as { _core: { registerCsiHandler(id: { prefix?: string; final: string }, act: (args: { params: Int32Array }) => boolean): void } };
  // 大きすぎる回数（スクロール、行の挿入と削除、直前の文字の繰り返し、タブの移動）は、その数だけ繰り返し、画面全体が固まる
  for (const final of 'STLMbIZ') core.registerCsiHandler({ final }, ({ params }) => ((params[0] = Math.min(params[0]!, LARGEST)), false));
  // 右下の隅での「ここまでを消す」（1）は、例外が出て続きを描かなくなることがある。同じ意味の「全部を消す」（2）にする
  for (const prefix of [undefined, '?'])
    core.registerCsiHandler({ prefix, final: 'J' }, ({ params }) => {
      if (params[0] === 1 && term.buffer.active.cursorX >= term.cols - 1 && term.buffer.active.cursorY >= term.rows - 1) params[0] = 2;
      return false;
    });
  // 中のプログラムからのコピー（OSC 52）。読み取り（?）には答えない。描き直しの間は、もう済んだものなので、しない
  term.parser.registerOscHandler(52, (data) => {
    const encoded = data.slice(data.indexOf(';') + 1);
    if (config.program_can_copy && !replaying && encoded !== '?') {
      try {
        clipboard.copy(new TextDecoder().decode(Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0))));
      } catch {
        // base64 として読めないもの。プログラムの出力なので、知らせない
      }
    }
    return true;
  });
  term.onResize((size) => void (redrawing() || onResize(size)));

  /** 文字の途中で切れて届いても、つなげて読む（xterm.js に任せると、「。」などが消えることがある） */
  let decoder = new TextDecoder();
  const read = (bytes: Uint8Array) => decoder.decode(bytes, { stream: true });

  const resized = new ResizeObserver(refit);
  resized.observe(host);
  // 画素の比が違う画面へ窓を移したとき。要素の大きさは変わらない
  let density: MediaQueryList | undefined;
  const watchDensity = () => {
    density?.removeEventListener('change', moved);
    density = matchMedia(`(resolution: ${devicePixelRatio}dppx)`);
    density.addEventListener('change', moved);
  };
  const moved = () => {
    watchDensity();
    refit();
  };
  watchDensity();
  const recolor = () => (term.options = { theme: theme(), minimumContrastRatio: contrast() });
  dark.addEventListener('change', recolor);

  return {
    size: () => fitted,
    paste: (text) => void (redraws ? held.push(() => term.paste(text)) : term.paste(text)),
    redraw(seen, unseen, drawn) {
      if (!first) redraws++;
      first = false;
      decoder = new TextDecoder();
      // 端末の初期化（ESC c）。まだ描いていない出力の後に効くよう、出力として流す
      term.write('\x1bc', () => {
        replaying = true;
        key = /^\x1b\]7999;\d+;\d+;(\d+)\x07/.exec(new TextDecoder().decode(seen.subarray(0, 64)))?.[1];
      });
      term.write(read(seen), () => (replaying = false));
      term.write(read(unseen), () => {
        redraws--;
        refit();
        // 描き直しの間のフォーカスの通知は捨てている（REPLY）。戻ってきたことを知らせ直す
        if (term.modes.sendFocusMode && document.hasFocus() && document.activeElement === term.textarea) onInput(new TextEncoder().encode('\x1b[I'), true);
        if (!redraws) held.splice(0).forEach((send) => send());
        drawn();
      });
    },
    data: (bytes, drawn) => term.write(read(bytes), drawn),
    focus: () => term.focus(),
    configure(next) {
      const font = fonts(next);
      const redraw = Object.entries(font).some(([name, value]) => term.options[name as keyof typeof font] !== value);
      config = next;
      term.options = options(next);
      if (!redraw) return;
      rebuild(font);
      refit();
    },
    find(text, direction) {
      if (!text) {
        search.clearDecorations();
        term.options.theme = theme();
        return;
      }
      // 色は #RRGGBB でしか渡せない
      const color = (name: string) => {
        const probe = host.appendChild(document.createElement('i'));
        probe.style.color = `var(${name})`;
        const parts = getComputedStyle(probe).color.match(/\d+/g) ?? [];
        probe.remove();
        return `#${parts.slice(0, 3).map((part) => Number(part).toString(16).padStart(2, '0')).join('')}`;
      };
      const [matchBackground, activeMatchBackground] = [color('--match'), color('--match-current')];
      const decorations = { matchBackground, activeMatchBackground, matchOverviewRuler: matchBackground, activeMatchColorOverviewRuler: activeMatchBackground };
      // 今いる所は選択範囲にもなり、その色が上に塗られる
      const [selectionBackground, selectionForeground] = [activeMatchBackground, color('--fg')];
      if (term.options.theme?.selectionBackground !== selectionBackground) {
        term.options.theme = { ...theme(), selectionBackground, selectionInactiveBackground: selectionBackground, selectionForeground };
      }
      if (direction === 'older') search.findPrevious(text, { decorations });
      else search.findNext(text, { decorations });
    },
    dispose() {
      host.removeEventListener('webglcontextlost', restore, true);
      host.removeEventListener('paste', paste, true);
      host.removeEventListener('contextmenu', noMenu, true);
      host.removeEventListener('mousedown', endMarks, true);
      host.removeEventListener('mousedown', copySelected, true);
      host.removeEventListener('mouseup', mouseup, true);
      host.removeEventListener('copy', copy, true);
      resized.disconnect();
      density?.removeEventListener('change', moved);
      clearTimeout(restoring);
      dark.removeEventListener('change', recolor);
      stopComposition();
      release(() => term.dispose());
    },
  };
}

/**
 * WebGL の描画は、ます目の幅を「文字の幅 × 画素の比」の切り捨てで決める。幅が奇数だと、半分や 4 分の 1 のブロック文字の
 * 境目が 0.5 画素に来てにじみ、すき間の線に見える。奇数なら字間を 1 画素足して偶数にする。
 * WebGL を読み込む前に呼ぶ（読み込んだ後に字間を変えると描画が止まる）。
 * shortcut: 開いたときに 1 回だけ決める。画素の比が違う画面へ移してすき間が出たら見直す
 */
function evenCellWidth(term: Terminal): void {
  const context = new OffscreenCanvas(1, 1).getContext('2d')!;
  // xterm.js と同じ測り方
  context.font = `${term.options.fontSize}px ${term.options.fontFamily}`;
  const { width } = context.measureText('W');
  if (Math.floor(width * devicePixelRatio) % 2 === 1) term.options.letterSpacing = 1;
}
