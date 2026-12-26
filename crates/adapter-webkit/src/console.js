// ページと同じ世界で動く。console に出たものを、kit に渡す（`browser.log` を使ったページだけに入れる）。ページは、これを偽れる。
(() => {
  if (console.log.kept) return;
  const { dispatchEvent, CustomEvent, JSON, String, Error } = globalThis;
  const show = (one) => {
    if (typeof one === 'string') return one;
    if (one instanceof Error) return one.stack ? `${one}\n${one.stack}` : `${one}`;
    try {
      return JSON.stringify(one) ?? String(one);
    } catch {
      return String(one);
    }
  };
  for (const level of ['debug', 'log', 'info', 'warn', 'error']) {
    const own = console[level];
    console[level] = function (...all) {
      try {
        dispatchEvent.call(window, new CustomEvent('kit-log', { detail: `[${level}] ${all.map(show).join(' ').slice(0, 2000)}` }));
      } catch {}
      return own.apply(this, all);
    };
    console[level].kept = true;
  }
})()
