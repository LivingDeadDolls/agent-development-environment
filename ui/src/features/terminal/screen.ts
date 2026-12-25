import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { WebglAddon } from '@xterm/addon-webgl';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import type { TerminalConfig } from '../../domain/config.ts';
import { droppedText } from '../../domain/shell-path.ts';
import { pastedText, replacedKey } from '../../domain/terminal-input.ts';
import { ANSI } from '../../domain/theme.ts';
import { trimIndent } from '../../domain/trim-indent.ts';
import type { HostPort } from '../../ports/host.ts';
import type { TerminalSink, TerminalSize } from '../../ports/terminal.ts';
import { installClear } from './clear.ts';
import { installComposition } from './composition.ts';
import { installImages } from './images.ts';
import { installKeys } from './keys.ts';
import { installLigatures } from './ligatures.ts';
import { installLinks, type LinkActions } from './links.ts';
import { speedUpSearch } from './search.ts';
import { tame } from './tame.ts';
import { installTyping } from './typing.ts';

export interface FindOptions {
  /** 大文字と小文字を区別する */
  caseSensitive: boolean;
  regex: boolean;
}

/** 端末の画面。xterm.js を知っているのは、このファイルと、ここから使う隣のファイルだけ。 */
export interface Screen extends Omit<TerminalSink, 'exit' | 'stopped' | 'lost'> {
  size(): TerminalSize;
  /** 貼り付けとして打ち込む */
  paste(text: string): void;
  focus(): void;
  /** 出力の中を探し、見つかった所に移る。older は上（古いほう）へ、newer は下へ。空文字なら、印を消す */
  find(text: string, direction: 'older' | 'newer', options: FindOptions): void;
  /** 選んである文字。無ければ空 */
  selected(): string;
  selectAll(): void;
  /** 遡れる分も含めた、全部の文字。折り返しただけの行は、つなぐ */
  text(): string;
  /** 設定が変わった */
  configure(config: TerminalConfig): void;
  /** 下から何行さかのぼって読んでいるか */
  reading(): number;
  /** 配色か、背景を透かすかが変わった */
  recolor(seeThrough: boolean): void;
  dispose(): void;
}

interface Options {
  /** 読み上げの名前 */
  label: string;
  config: TerminalConfig;
  /** 背景を塗らずに、下を見せる */
  seeThrough: boolean;
  clipboard: Pick<HostPort, 'copy' | 'paste' | 'clipboardFiles'>;
  /** 利用者が打った・貼った・マウスで操作したもの */
  onInput(data: Uint8Array, reply: boolean): void;
  onResize(size: TerminalSize): void;
  /** 右クリックされた */
  onMenu(event: MouseEvent): void;
  /** 開いたときに、下からさかのぼっておく行数 */
  reading: number;
  links: LinkActions;
  /** 見つかった数と、今いる所（上から 1、2…。多すぎて数えないときは 0） */
  onFound(count: number, index: number): void;
}

/** 出力を読んで、xterm.js が自動で返すもの（端末への問い合わせの答えと、フォーカスの通知） */
const REPLY = /^\x1b(?:\[[?>]?[\d;]*\$?[cnRyIOt]|\[\?[\d;]+[uS]|[\]P_].)/;

/** 描き直しの出力に入っている、端末の大きさが変わった印（`ESC ] 7999 ; 桁 ; 行 ; 合言葉 BEL`。crates/terminal/src/history.rs と同じ） */
const RESIZED = 7999;
/** 印として受け取る桁と行の上限。中のプログラムも同じものを出力できるので、大きすぎる画面を作らせない */
const LARGEST = 1000;
/** 描画を失ったときに、すぐ作り直してよい間隔（ms）。見えている画面だけで上限を超えていると、作り直すたびにほかの画面が失われる */
const RETRY = 10_000;

// shortcut: 日本語の大きさは Menlo の幅に合わせてある（app.css の Terminal CJK）。幅の違うフォントでは、日本語の字間が変わる
const fonts = ({ font, font_size, font_weight, bold_weight, line_height }: TerminalConfig) => ({ fontFamily: `${font && `'${font}', `}Menlo, 'Terminal CJK', monospace`, fontSize: font_size, fontWeight: font_weight as 400, fontWeightBold: bold_weight as 700, lineHeight: line_height });
/** 描画を作り直さずに変えられるもの。遡れる行が 0 だと、xterm.js は、幅を狭めたときに最後の行を見せない */
const options = ({ option_as_alt, word_separators, cursor, cursor_blink, scrollback, bright_bold, scroll_speed, scroll_fast, scroll_on_input }: TerminalConfig) => ({ macOptionIsMeta: option_as_alt, wordSeparator: ` ${word_separators}`, cursorStyle: cursor, cursorBlink: cursor_blink, scrollback: Math.max(scrollback, 1), drawBoldTextInBrightColors: bright_bold, scrollSensitivity: scroll_speed, fastScrollSensitivity: scroll_fast, scrollOnUserInput: scroll_on_input });

/**
 * 文字の絵を、画面の要素の中で作らせる。xterm.js は、英数字の絵を先に作っておくが、何か描くまでは要素の外で作るので、
 * CSS のなめらかさ（app.css）が効かず、開き方によって文字が太くなる。描画を作るたびに、画面に付けた後で呼ぶ。
 */
const drawInside = (term: Terminal, webgl: WebglAddon) => {
  const { _renderer: renderer } = webgl as unknown as { _renderer?: { _charAtlas?: { _tmpCanvas: HTMLCanvasElement } } };
  const enter = () => {
    const canvas = renderer?._charAtlas?._tmpCanvas;
    if (!canvas) return;
    canvas.style.display = 'none';
    term.element!.append(canvas);
  };
  enter();
  // 知らせが来てから、新しいものに替わる
  webgl.onChangeTextureAtlas(() => queueMicrotask(enter));
};

/** xterm.js の、文字の色の値にある「反転」と、背景の色の値にある「色の種類」（0 なら既定の色）。Constants.ts と同じ */
const [INVERSE, COLOR_MODE] = [0x4000000, 0x3000000];
/**
 * 背景を透かしていると、xterm.js は、薄い文字・斜体・下線などの後ろを既定の色で四角く塗り、薄い文字をさらに薄くする。
 * 塗らないものは幅を 0 にし、重ねた所が透けないようにする。描画を作るたびに、画面に付けた後で呼ぶ。
 */
const paintThrough = (webgl: WebglAddon) => {
  type Draw = (vertices: unknown, offset: number, fg: number, bg: number, from: number, to: number, y: number) => void;
  const { _renderer: renderer } = webgl as unknown as { _renderer?: { _gl: WebGL2RenderingContext; _rectangleRenderer: { value: { _updateRectangle: Draw } } } };
  // WebGL が使えず、xterm.js が標準の描画に戻した
  if (!renderer) return;
  const { _gl: gl, _rectangleRenderer: { value: boxes } } = renderer;
  gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  const draw = boxes._updateRectangle;
  boxes._updateRectangle = (vertices, offset, fg, bg, from, to, y) => draw.call(boxes, vertices, offset, fg, bg, from, fg & INVERSE || bg & COLOR_MODE ? to : from, y);
};

/** 要素いっぱいに広がる画面を作る。文字と背景は要素の色に合わせる。 */
export function createScreen(host: HTMLElement, { label, config, seeThrough, clipboard, onInput, onResize, onMenu, reading, links, onFound }: Options): Screen {
  Terminal.strings.promptLabel = label;
  const theme = () => {
    const style = getComputedStyle(host);
    const { borderTopColor: panel, color } = style;
    // 配色で決めていない色は、xterm.js の既定のものになる
    const ansi = Object.fromEntries(ANSI.map((name) => [name, style.getPropertyValue(`--ansi-${name}`).trim() || undefined]));
    // 選んだ範囲とカーソルの下の文字の既定の色は、暗い背景用。明るい背景では見えない
    const thin = (rgb: string, alpha: number) => rgb.replace(/^rgb\((.+)\)$/, `rgba($1, ${alpha})`);
    return { ...ansi, background: seeThrough ? thin(panel, 0) : panel, foreground: color, cursor: color, cursorAccent: panel, selectionBackground: thin(color, 0.3) };
  };
  /** 片付けるときに、まとめて外す */
  const listeners = new AbortController();
  /** xterm.js より先に受け取る */
  const early = { capture: true, signal: listeners.signal };
  const dark = matchMedia('(prefers-color-scheme: dark)');
  // 多くの CLI の色は暗い背景が前提で、明るい背景では白や黄が読めない。明るいときだけ、読める濃さまで寄せる
  const contrast = () => config.contrast || (dark.matches ? 1 : 4.5);
  const term = new Terminal({
    ...fonts(config),
    ...options(config),
    rightClickSelectsWord: false,
    theme: theme(),
    // 塗らない分、描くのが重くなるので、要るときだけ
    allowTransparency: seeThrough,
    minimumContrastRatio: contrast(),
    // 検索の印（decoration）と、文字の幅の表に要る
    allowProposedApi: true,
    // 幅が決まっていない文字（①など）を、1 ますに収める。隣の文字に重なって読めない
    rescaleOverlappingGlyphs: true,
    // 明暗の切り替わりは、下で自分で知らせる（頼んだプログラムが終わった後のものを、core が捨てられるように）
    vtExtensions: { colorSchemeQuery: false },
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
      evenCellWidth(term);
      term.loadAddon(webgl);
      return webgl;
    } catch (e) {
      reportError(e);
      return null;
    }
  };
  // 画面に付けるより先に読み込む。後にすると、xterm.js が標準の描画を先に作り、そのたびに WebKit のメモリが増える
  let webgl = accelerate();
  term.open(host);
  if (webgl) drawInside(term, webgl);
  if (seeThrough && webgl) paintThrough(webgl);
  let images = config.images ? installImages(term) : null;
  let unjoin = config.ligatures ? installLigatures(term) : () => {};
  installLinks(term, links);
  installTyping(term, host, listeners.signal);
  installComposition(term, listeners.signal);
  installClear(term);
  const search = new SearchAddon();
  /** 前に探したときの、探し方 */
  let chosen = '';
  term.loadAddon(search);
  speedUpSearch(search);
  search.onDidChangeResults(({ resultCount, resultIndex }) => onFound(resultCount, resultIndex + 1));
  const asked = installKeys(term);
  term.attachCustomKeyEventHandler((event) => {
    // 変換中の、日本語入力が使わなかったキー（⌘ だけや、⌘F など）。渡すと、xterm.js は途中の文字を送り、確定したときにもう一度送る
    if (event.isComposing && event.keyCode !== 229) return false;
    const scroll = event.metaKey && { Home: () => term.scrollToTop(), End: () => term.scrollToBottom(), PageUp: () => term.scrollPages(-1), PageDown: () => term.scrollPages(1) }[event.key];
    if (scroll) {
      event.preventDefault();
      if (event.type === 'keydown') scroll();
      return false;
    }
    // ⌘ を押しながらの Enter は送らない。xterm.js に渡すと、ただの Enter になり、打ちかけのものが実行される
    if (event.metaKey && event.key === 'Enter') return false;
    // ダイアログを Esc で閉じると、WebKit は続きの keypress を、フォーカスの戻った先（ここ）に送る。
    // 渡すと Esc が送られ、中のエージェントが中断と受け取る。ふつうの Esc は keydown で送るので、こちらは要らない
    if (event.type === 'keypress' && event.key === 'Escape') return false;
    // 変換を確定する Enter は、そのまま渡す（WebKit では、isComposing が先に false になり、keyCode の 229 だけが残る）
    if (event.isComposing || event.keyCode === 229) return true;
    // ⌘ の付くキーは、どのプログラムの中でも、このアプリと macOS のもの
    const coded = event.metaKey ? null : asked(event, config);
    const sent = coded ?? replacedKey(event, config);
    if (sent === null) return true;
    // 止めないと、入力欄に改行などが入り、変換の位置がずれる
    event.preventDefault();
    // 離したことを知らせるだけでは、さかのぼって読んでいる所や、選んだ範囲を変えない
    if (coded !== null || event.type === 'keydown') term.input(sent, event.type === 'keydown');
    return false;
  });
  /** まだ送っていない、ホイールの動き（送る数） */
  let wheel = 0;
  // 遡れる出力の無い全画面のプログラム（less など）には、動いた行の数だけ矢印を送る。xterm.js は、いくつ動いても 1 つしか送らない
  term.attachCustomWheelEventHandler((event) => {
    const { deltaMode, deltaY, altKey, ctrlKey, shiftKey, clientX, clientY } = event;
    /** ホイールの知らせを、自分で受け取るプログラム */
    const told = term.modes.mouseTrackingMode !== 'none';
    // 行で数えるもの（下で渡し直したもの）は、そのまま 1 つ送られる
    if (deltaMode || !deltaY || shiftKey || (!told && term.buffer.active.type !== 'alternate')) return true;
    event.preventDefault();
    if (Math.sign(wheel) !== Math.sign(deltaY)) wheel = 0;
    const lines = (deltaY * term.rows) / term.element!.querySelector('.xterm-screen')!.clientHeight;
    // 知らせ 1 つで何行動くかは、プログラムが決める。xterm.js の送り方に合わせているものもあるので、1 倍なら、同じ数（1 回に 1 つまで）にする
    wheel += config.scroll_programs * (told ? Math.max(-1, Math.min(1, Math.abs(deltaY) < 50 ? lines * 0.3 : lines)) : lines);
    const count = Math.trunc(wheel);
    wheel -= count;
    if (told) for (let i = 0; i < Math.abs(count); i++) event.target!.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaMode: 1, deltaY: Math.sign(count), altKey, ctrlKey, clientX, clientY }));
    else if (count) term.input(`\x1b${term.modes.applicationCursorKeysMode ? 'O' : '['}${count < 0 ? 'A' : 'B'}`.repeat(Math.abs(count)));
    return false;
  });
  /** 描画を作ったときの、画素の比。画面の拡大率でも変わる */
  let ratio = devicePixelRatio;
  /** 描画を作り直す。WebGL を付けたまま字間を変えると、描画が止まる */
  const rebuild = (font: ReturnType<typeof fonts>) => {
    webgl?.dispose();
    term.options = { letterSpacing: 0, ...font };
    webgl = accelerate();
    if (webgl) drawInside(term, webgl);
    if (seeThrough && webgl) paintThrough(webgl);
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
  host.addEventListener('webglcontextlost', restore, early);
  fit.fit();

  /** もう答えてある出力を描いている。もう一度答えると、プロンプトに打たれてしまう */
  let replaying = false;
  /** 描き直しの最初にある、大きさの印の合言葉。違うものは、中のプログラムが出したもの（何百回も大きさを変えさせて、画面を固められる） */
  let key: string | undefined;
  /** 描き終えていない描き直しの数。最初の 1 つは、付いたときに必ず届く */
  let redraws = 1;
  let first = true;
  /** 貼り付けた画像などを、まだ読んでいる数 */
  let loading = 0;
  /**
   * 描き直しの間や、画像などを読む間に、打った・貼ったもの。終わってから順に送る。端末のモードが戻る前に貼ると、
   * 複数行がまとまりとして送られず、途中の改行で実行されてしまう
   */
  const held: (() => void)[] = [];
  const holding = () => redraws > 0 || loading > 0;
  const sendHeld = () => {
    if (!holding()) held.splice(0).forEach((send) => send());
  };
  term.onData((data) => {
    const reply = REPLY.test(data);
    if (reply && replaying) return;
    const send = () => onInput(new TextEncoder().encode(data), reply);
    if (holding() && !reply) held.push(send);
    else send();
  });
  const pasteText = (text: string) => void (holding() ? held.push(() => term.paste(text)) : term.paste(text));
  const paste = (event: ClipboardEvent) => {
    event.preventDefault();
    event.stopPropagation();
    const { clipboardData } = event;
    const text = pastedText(clipboardData?.getData('text/plain') ?? '');
    if (text && !clipboardData?.types.includes('Files')) return pasteText(text);
    // 画像と、Finder でコピーしたファイルは、落としたときと同じく、パスにする。何も無くても、空のまま送る
    // （空の貼り付けを合図に、クリップボードを読む CLI がある）
    let paths: string[] = [];
    loading++;
    held.push(() => term.paste(droppedText(paths) || text));
    void clipboard
      .clipboardFiles()
      .then((found) => (paths = found))
      .finally(() => (loading--, sendHeld()));
  };
  // 右クリックは xterm.js に渡さない。選んだ文字を入力欄に入れるので、次の日本語の変換が、その文字数だけ欠ける
  const menu = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
    // 右クリックで貼り付ける設定でも、⌃ を押しながらのクリックでは、メニューを出せる
    if (config.paste_on_right_click && !event.ctrlKey) pasteByMouse();
    else if (!forProgram(event)) onMenu(event);
  };
  /** マウスを使っている中のプログラムに、右クリックを任せるか。文字を選んであるときと、⌃ を押しながらのクリックでは、メニューを出す */
  const forProgram = ({ ctrlKey }: MouseEvent) => term.modes.mouseTrackingMode !== 'none' && !ctrlKey && !term.hasSelection();
  // メニューを出すときは、押したことも xterm.js に渡さない。⌃ を押しながらだと、選んだ文字を消し、コピーできない
  const beforeMenu = (event: MouseEvent) => {
    const { button, ctrlKey } = event;
    const opens = button === 0 ? ctrlKey : button === 2 && !config.paste_on_right_click;
    if (!opens || forProgram(event)) return;
    event.preventDefault();
    event.stopPropagation();
    term.focus();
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
  const copySelected = ({ button, altKey, ctrlKey, shiftKey }: MouseEvent) => {
    if (button !== 0 || ctrlKey) return;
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
  host.addEventListener('paste', paste, early);
  host.addEventListener('contextmenu', menu, early);
  host.addEventListener('mousedown', endMarks, early);
  host.addEventListener('mousedown', copySelected, early);
  host.addEventListener('mousedown', beforeMenu, early);
  host.addEventListener('mouseup', mouseup, early);
  host.addEventListener('copy', copy, early);
  // 古い形式のマウスの通知。1 文字が 1 バイト
  term.onBinary((data) => onInput(Uint8Array.from(data, (c) => c.charCodeAt(0)), false));

  /** 描き直しの間、端末は、その出力をしたときの大きさにしておく。違う幅で描くと、幅いっぱいに書いて消すものが消し残る */
  const redrawing = () => redraws > 0 && !first;
  /** 要素に合わせた大きさ */
  const measured = ({ cols, rows }: { cols: number; rows: number }): TerminalSize => {
    const { width, height } = term.dimensions?.css.cell ?? { width: 0, height: 0 };
    return { cols, rows, width: Math.round(cols * width), height: Math.round(rows * height) };
  };
  let fitted = measured(term);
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
    // 一番上は、数えずに見つかる
    if (!line) lines = -1;
    /** 折り返しの先頭から、何文字目を読んでいるか */
    const inside = kept?.at === viewportY ? kept.inside : (viewportY - line) * cols;
    resize();
    if (term.cols === cols && term.rows === rows) return;
    // 一度さかのぼった後は、xterm.js は、大きさを変えてもスクロールの高さを合わせ直さない（次のスクロールが何百行も飛ぶ）。
    // 公開の scrollToLine も、まだ古い高さから動かすので、ずれる
    const { _viewport: viewport } = (term as unknown as { _core: { _viewport: { _sync(): void; scrollToLine(line: number, now: boolean): void } } })._core;
    viewport._sync();
    // 広げて元に戻すと、行の番号も元に戻り、_sync だけでは合わない
    if (viewportY >= baseY) return viewport.scrollToLine(term.buffer.active.viewportY, true);
    kept = { at: find((_, back) => back === lines) + Math.floor(inside / term.cols), inside };
    viewport.scrollToLine(kept.at, true);
  };
  const refit = () => {
    if (redrawing()) return;
    if (devicePixelRatio !== ratio) rebuild(fonts(config));
    keepReading(() => fit.fit());
    fitted = measured(term);
  };
  term.parser.registerOscHandler(RESIZED, (data) => {
    const [cols, rows] = data.split(';').map(Number);
    if (redrawing() && key && data.endsWith(`;${key}`) && cols > 0 && rows > 0 && cols <= LARGEST && rows <= LARGEST) {
      // 公開の resize は、残りの出力を先に全部描く。読んでいる途中のここから呼ぶと、同じ出力を 2 回読む
      const { _core: core } = term as unknown as { _core: { _bufferService: { resize(cols: number, rows: number): void } } };
      core._bufferService.resize(Math.max(cols, 2), rows);
    }
    return true;
  });
  tame(term, LARGEST);
  // 明るい・暗いの切り替わりを、中のプログラムに知らせる（mode 2031。xterm.js は知らない）
  let tellsScheme = false;
  const tellScheme = () => tellsScheme && term.input(`\x1b[?997;${dark.matches ? 1 : 2}n`, false);
  for (const final of ['h', 'l'])
    term.parser.registerCsiHandler({ prefix: '?', final }, (modes) => {
      // ほかのモードと一緒に頼まれたものは、core が見分けられないので、受けない
      if (modes.length === 1 && modes[0] === 2031) tellsScheme = final === 'h';
      return false;
    });
  // 端末の初期化。頼んだプログラムが終わった後のものは、core が捨てる（プロンプトで頼むシェルがあるので、ここでは分からない）
  term.parser.registerEscHandler({ final: 'c' }, () => ((tellsScheme = false), false));
  term.parser.registerCsiHandler({ prefix: '?', intermediates: '$', final: 'p' }, ([mode]) => {
    if (mode !== 2031) return false;
    term.input(`\x1b[?2031;${tellsScheme ? 1 : 2}$y`, false);
    return true;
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
  term.onResize((size) => void (redrawing() || onResize(measured(size))));

  /** 文字の途中で切れて届いても、つなげて読む（xterm.js に任せると、「。」などが消えることがある） */
  let decoder = new TextDecoder();
  const read = (bytes: Uint8Array) => decoder.decode(bytes, { stream: true });

  const resized = new ResizeObserver(refit);
  resized.observe(host);
  // 画素の比が違う画面へ窓を移したとき。要素の大きさは変わらない。devicePixelRatio の値で聞くと、拡大しているときに合わない
  matchMedia('(min-resolution: 1.5dppx)').addEventListener('change', refit, { signal: listeners.signal });
  const recolor = () => {
    term.options = { theme: theme(), minimumContrastRatio: contrast() };
    tellScheme();
  };
  dark.addEventListener('change', recolor, { signal: listeners.signal });

  return {
    size: () => fitted,
    paste: pasteText,
    redraw(seen, unseen, drawn) {
      if (!first) redraws++;
      first = false;
      decoder = new TextDecoder();
      // 端末の初期化（ESC c）。まだ描いていない出力の後に効くよう、出力として流す
      term.write('\x1bc', () => {
        replaying = true;
        key = /^\x1b\]7999;\d+;\d+;(\d+)\x07/.exec(new TextDecoder().decode(seen.subarray(0, 64)))?.[1];
      });
      term.write(read(seen), () => {
        replaying = false;
        // 離れている間の出力（unseen）を描く前に戻す。後だと、増えた分だけずれる
        if (reading) term.scrollLines(-reading);
        reading = 0;
      });
      term.write(read(unseen), () => {
        redraws--;
        refit();
        // 描き直しの間のフォーカスの通知は捨てている（REPLY）。戻ってきたことを知らせ直す
        if (term.modes.sendFocusMode && document.hasFocus() && document.activeElement === term.textarea) onInput(new TextEncoder().encode('\x1b[I'), true);
        // 見えていない間に、切り替わったかもしれない
        tellScheme();
        sendHeld();
        drawn();
      });
    },
    data: (bytes, drawn) => term.write(read(bytes), drawn),
    focus: () => term.focus(),
    configure(next) {
      const font = fonts(next);
      const redraw = Object.entries(font).some(([name, value]) => term.options[name as keyof typeof font] !== value);
      const joins = next.ligatures !== config.ligatures || next.font !== config.font;
      config = next;
      term.options = { ...options(next), minimumContrastRatio: contrast() };
      if (!!images !== next.images) {
        images?.dispose();
        images = next.images ? installImages(term) : null;
      }
      if (redraw) rebuild(font);
      if (joins) {
        unjoin();
        unjoin = next.ligatures ? installLigatures(term) : () => {};
      }
      if (redraw) refit();
    },
    recolor(next) {
      const redraw = seeThrough !== next;
      seeThrough = next;
      recolor();
      if (!redraw) return;
      term.options.allowTransparency = seeThrough;
      rebuild(fonts(config));
      refit();
    },
    selected,
    selectAll: () => term.selectAll(),
    text() {
      const { active } = term.buffer;
      let text = '';
      for (let y = 0; y < active.length; y++) {
        const wraps = active.getLine(y + 1)?.isWrapped;
        text += active.getLine(y)!.translateToString(!wraps) + (wraps ? '' : '\n');
      }
      return `${text.trimEnd()}\n`;
    },
    find(text, direction, options) {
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
      // 部品は、探し方だけを変えたときに、印と数を直さない
      if (String(Object.values(options)) !== chosen) search.clearDecorations();
      chosen = String(Object.values(options));
      if (direction === 'older') search.findPrevious(text, { ...options, decorations });
      else search.findNext(text, { ...options, decorations });
    },
    reading: () => reading || term.buffer.normal.baseY - term.buffer.normal.viewportY,
    dispose() {
      // ほかのタブへ移っても、フォーカスは外れたことにならない。離れたときに保存する設定の vim などに知らせる
      if (term.modes.sendFocusMode) onInput(new TextEncoder().encode('\x1b[O'), true);
      resized.disconnect();
      clearTimeout(restoring);
      listeners.abort();
      term.dispose();
    },
  };
}

/**
 * WebGL の描画は、ます目の幅を「文字の幅 × 画素の比」の切り捨てで決める。幅が奇数だと、半分や 4 分の 1 のブロック文字の
 * 境目が 0.5 画素に来てにじみ、すき間の線に見える。奇数なら字間を 1 画素足して偶数にする。
 * WebGL を読み込む前に呼ぶ（読み込んだ後に字間を変えると描画が止まる）。
 */
function evenCellWidth(term: Terminal): void {
  const context = new OffscreenCanvas(1, 1).getContext('2d')!;
  // xterm.js と同じ測り方
  context.font = `${term.options.fontSize}px ${term.options.fontFamily}`;
  const { width } = context.measureText('W');
  if (Math.floor(width * devicePixelRatio) % 2 === 1) term.options.letterSpacing = 1;
}
