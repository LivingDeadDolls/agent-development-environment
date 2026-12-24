import { tick } from 'svelte';

/** 分類の中身を入れ替えて（一覧と詳細など）、先頭から見せる。top は、その分類の一番上に置いた要素。 */
export async function turnPage(top: HTMLElement, swap: () => void): Promise<void> {
  swap();
  // ダブルクリックの 2 回目は、替わった画面の同じ所（スイッチなど）に届く
  const again = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };
  addEventListener('click', again, true);
  setTimeout(() => removeEventListener('click', again, true), 250);
  await tick();
  top.scrollIntoView({ block: 'end' });
}
