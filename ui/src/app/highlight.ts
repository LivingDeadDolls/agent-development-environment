import { highlightTree } from '@lezer/highlight';
import { linesOf, LONG_LINE, type Colored, type Hunk } from '../domain/patch.ts';
import { loadLanguage } from './languages.ts';
import { syntax } from './syntax.ts';

/** これより長いもの（文字の数）は、色分けしない。時間がかかり、画面が止まる */
const LONG = 200_000;

let mounted = false;
/** 色の指定を、画面に 1 度だけ足す。エディターと同じもの */
function mount() {
  if (mounted) return;
  mounted = true;
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(syntax.module?.getRules() ?? '');
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
}

/** コードを、行ごとに色分けする。言語が分からないか、長すぎれば null。 */
export async function highlight(path: string, lines: string[]): Promise<Colored[][] | null> {
  const text = lines.join('\n');
  if (text.length > LONG || lines.some((line) => line.length > LONG_LINE)) return null;
  const language = (await loadLanguage(path, lines[0] ?? ''))?.language;
  if (!language) return null;
  mount();
  let at = 0;
  const starts = lines.map((line) => (at += line.length + 1) - line.length - 1);
  const found = lines.map((): Colored[] => []);
  let row = 0;
  highlightTree(language.parser.parse(text), syntax, (from, to, name) => {
    while (row + 1 < starts.length && starts[row + 1]! <= from) row++;
    // 長いコメントなどは、行をまたぐ
    for (let i = row; i < starts.length && starts[i]! < to; i++) {
      const [start, end] = [Math.max(from - starts[i]!, 0), Math.min(to - starts[i]!, lines[i]!.length)];
      if (start < end) found[i]!.push([start, end, name]);
    }
  });
  return found;
}

/** 差分の色分け。前と後の側の、行の番号 → 色を付ける所。text は、後の側の行の全部（読んであれば。長いコメントの途中からでも、正しく分かる）。 */
export async function colorsOf(path: string, hunks: Hunk[], text: string[] | null): Promise<{ old: Map<number, Colored[]>; new: Map<number, Colored[]> }> {
  const side = async (which: 'old' | 'new') => {
    const found = new Map<number, Colored[]>();
    const add = async (numbers: number[], lines: string[]) => (await highlight(path, lines))?.forEach((colored, i) => found.set(numbers[i]!, colored));
    if (which === 'new' && text) await add(text.map((_, i) => i + 1), text);
    else {
      for (const hunk of hunks) {
        const lines = linesOf(hunk).filter((line) => line[which] !== null);
        await add(lines.map((line) => line[which]!), lines.map((line) => line.text));
      }
    }
    return found;
  };
  return { old: await side('old'), new: await side('new') };
}
