/** これより短い間で続いたクリックは、ダブルクリックの 2 回目とみなす（ミリ秒） */
const DOUBLE = 250;

/** 押して画面が替わった後に、ダブルクリックの 2 回目が、替わった画面の同じ所に届かないようにする。 */
export function dropSecond(): void {
  const again = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };
  addEventListener('click', again, true);
  setTimeout(() => removeEventListener('click', again, true), DOUBLE);
}

/**
 * ダブルクリックの 2 回目を捨てる。押した行が消えて次の行が詰まって来ると、それまで押してしまう。
 * クリックの数（detail）では見ない。間を空けて続けて押したものや、窓を前に出した直後の 1 回まで捨ててしまう。
 * 行ごとではなく、並びに 1 つ作る（2 回目は、次の行に届く）。
 */
export function single<A extends unknown[]>(act: (...args: A) => void): (event: MouseEvent, ...args: A) => void {
  let last = -Infinity;
  return (event, ...args) => {
    if (event.timeStamp - last < DOUBLE) return;
    last = event.timeStamp;
    act(...args);
  };
}
