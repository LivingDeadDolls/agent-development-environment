import { tick } from 'svelte';
import { dropSecond } from '../../components/clicks.ts';

/** 分類の中身を入れ替えて（一覧と詳細など）、先頭から見せる。top は、その分類の一番上に置いた要素。 */
export async function turnPage(top: HTMLElement, swap: () => void): Promise<void> {
  swap();
  dropSecond();
  await tick();
  top.scrollIntoView({ block: 'end' });
}
