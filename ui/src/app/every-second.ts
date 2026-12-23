/** 窓が見えている間、1 秒ごとに読む。前のものが終わるまで、次は始めない。返した口で止める。 */
export function everySecond(read: () => Promise<void>): () => void {
  let timer = 0;
  let going = true;
  const next = async () => {
    if (!document.hidden) await read();
    if (going) timer = window.setTimeout(next, 1000);
  };
  void next();
  return () => {
    going = false;
    clearTimeout(timer);
  };
}
