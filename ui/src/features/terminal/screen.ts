import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { WebglAddon } from '@xterm/addon-webgl';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import type { TerminalSink, TerminalSize } from '../../ports/terminal.ts';
import { installComposition } from './composition.ts';
import { installLinks, type LinkActions } from './links.ts';

/** 端末の画面。xterm.js を知っているのはこのファイルだけ。 */
export interface Screen extends Omit<TerminalSink, 'exit' | 'lost'> {
  size(): TerminalSize;
  /** 貼り付けとして打ち込む */
  paste(text: string): void;
  focus(): void;
  /** 出力の中を探し、見つかった所に移る。older は上（古いほう）へ、newer は下へ。空文字なら、印を消す */
  find(text: string, direction: 'older' | 'newer'): void;
  dispose(): void;
}

interface Options {
  /** 読み上げの名前 */
  label: string;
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

/** 要素いっぱいに広がる画面を作る。文字と背景は要素の色に合わせる。 */
export function createScreen(host: HTMLElement, { label, onInput, onResize, links, onFound }: Options): Screen {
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
  // shortcut: 値は決め打ち。設定（config）を作るときに外から渡す
  const term = new Terminal({
    fontFamily: "Menlo, 'Terminal CJK', monospace",
    fontSize: 12,
    scrollback: 5000,
    rightClickSelectsWord: false,
    theme: theme(),
    minimumContrastRatio: contrast(),
    // 検索の印（decoration）に要る
    allowProposedApi: true,
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(host);
  installLinks(term, links);
  const stopComposition = installComposition(term);
  const search = new SearchAddon();
  term.loadAddon(search);
  search.onDidChangeResults(({ resultCount, resultIndex }) => onFound(resultCount, resultIndex + 1));
  // Shift+Enter は、改行（LF）を送る。エージェントの入力欄では、送信せずに改行になる。シェルでは Enter と同じ
  // shortcut: 好みが分かれるので、設定を作るときに切り替えられるようにする
  term.attachCustomKeyEventHandler((event) => {
    // ⌘ を押しながらの Enter は、メニューのもの。xterm.js に渡すと、Enter として送り、メニューに届かなくなる
    if (event.metaKey && event.key === 'Enter') return false;
    // ダイアログを Esc で閉じると、WebKit は続きの keypress を、フォーカスの戻った先（ここ）に送る。
    // 渡すと Esc が送られ、中のエージェントが中断と受け取る。ふつうの Esc は keydown で送るので、こちらは要らない
    if (event.type === 'keypress' && event.key === 'Escape') return false;
    // 変換を確定する Enter は、そのまま渡す（WebKit では、isComposing が先に false になり、keyCode の 229 だけが残る）
    if (event.key !== 'Enter' || !event.shiftKey || event.ctrlKey || event.altKey || event.isComposing || event.keyCode === 229) return true;
    // 止めないと、入力欄に改行が入り、変換の位置がずれる
    event.preventDefault();
    if (event.type === 'keydown') term.input('\n');
    return false;
  });
  // 罫線とブロック文字がすき間なくつながり、大量の出力も速い。使えない・途中で失われたら、標準の描画に戻る
  try {
    const webgl = new WebglAddon();
    webgl.onContextLoss(() => webgl.dispose());
    evenCellWidth(term);
    term.loadAddon(webgl);
  } catch (e) {
    reportError(e);
  }
  fit.fit();

  /** もう答えてある出力を描いている。もう一度答えると、プロンプトに打たれてしまう */
  let replaying = false;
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
    // タブと改行のほかの制御文字は除く。ESC は「貼り付けの終わり」の印（ESC [ 201 ~）を作れ、Ctrl-C は zsh の貼り付けを
    // 打ち切る。どちらも、その続きが打ったものとして実行される。
    // 文字が無くても送る（画像だけを貼ったとき、空の貼り付けを合図にクリップボードの画像を読む CLI がある）
    const text = (event.clipboardData?.getData('text/plain') ?? '').replace(/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/g, '');
    if (redraws) held.push(() => term.paste(text));
    else term.paste(text);
  };
  // 右クリックは xterm.js に渡さない。選んだ文字を入力欄に入れるので、次の日本語の変換が、その文字数だけ欠ける
  const noMenu = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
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
  // 古い形式のマウスの通知。1 文字が 1 バイト
  term.onBinary((data) => onInput(Uint8Array.from(data, (c) => c.charCodeAt(0)), false));

  /** 描き直しの間、端末は、その出力をしたときの大きさにしておく。違う幅で描くと、幅いっぱいに書いて消すものが消し残る */
  const redrawing = () => redraws > 0 && !first;
  /** 要素に合わせた大きさ */
  let fitted: TerminalSize = { cols: term.cols, rows: term.rows };
  const refit = () => {
    if (redrawing()) return;
    fit.fit();
    fitted = { cols: term.cols, rows: term.rows };
  };
  term.parser.registerOscHandler(RESIZED, (data) => {
    const [cols, rows] = data.split(';').map(Number);
    if (redrawing() && cols > 0 && rows > 0 && cols <= LARGEST && rows <= LARGEST) term.resize(cols, rows);
    return true;
  });
  term.onResize((size) => void (redrawing() || onResize(size)));

  const resized = new ResizeObserver(refit);
  resized.observe(host);
  const recolor = () => (term.options = { theme: theme(), minimumContrastRatio: contrast() });
  dark.addEventListener('change', recolor);

  return {
    size: () => fitted,
    paste: (text) => void (redraws ? held.push(() => term.paste(text)) : term.paste(text)),
    redraw(seen, unseen, drawn) {
      if (!first) redraws++;
      first = false;
      // 端末の初期化（ESC c）。まだ描いていない出力の後に効くよう、出力として流す
      term.write('\x1bc', () => (replaying = true));
      term.write(seen, () => (replaying = false));
      term.write(unseen, () => {
        redraws--;
        refit();
        // 描き直しの間のフォーカスの通知は捨てている（REPLY）。戻ってきたことを知らせ直す
        if (term.modes.sendFocusMode && document.hasFocus() && document.activeElement === term.textarea) onInput(new TextEncoder().encode('\x1b[I'), true);
        if (!redraws) held.splice(0).forEach((send) => send());
        drawn();
      });
    },
    data: (bytes, drawn) => term.write(bytes, drawn),
    focus: () => term.focus(),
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
      host.removeEventListener('paste', paste, true);
      host.removeEventListener('contextmenu', noMenu, true);
      host.removeEventListener('mousedown', endMarks, true);
      resized.disconnect();
      dark.removeEventListener('change', recolor);
      stopComposition();
      // 使えるのは同時に十数個まで。放っておくと、タブを何度も切り替えたときに、見えている画面の分が先に失われる
      const contexts = [...host.querySelectorAll('canvas')].map((canvas) => canvas.getContext('webgl2'));
      term.dispose();
      contexts.forEach((context) => context?.getExtension('WEBGL_lose_context')?.loseContext());
    },
  };
}

/**
 * WebGL の描画は、ます目の幅を「文字の幅 × 画素の比」の切り捨てで決める。幅が奇数だと、半分や 4 分の 1 のブロック文字の
 * 境目が 0.5 画素に来てにじみ、すき間の線に見える。奇数なら字間を 1 画素足して偶数にする。
 * WebGL を読み込む前に呼ぶ（読み込んだ後に字間を変えると描画が止まる）。
 * shortcut: xterm.js の内部を読み、開いたときに 1 回だけ決める。画素の比が違う画面へ移してすき間が出たら見直す
 */
function evenCellWidth(term: Terminal): void {
  const width = (term as unknown as { _core?: { _charSizeService?: { width?: number } } })._core?._charSizeService?.width;
  if (width && Math.floor(width * devicePixelRatio) % 2 === 1) term.options.letterSpacing = 1;
}
