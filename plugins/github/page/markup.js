// PR やコメントの本文。書いたのは知らない人なので、HTML の文字列を画面に入れない（innerHTML を使わない）。
// GitHub が整えた HTML（bodyHTML）を、動かない文書として読み（DOMParser は、スクリプトを動かさず、画像も読みに行かない）、
// 許した要素と属性だけを、1 つずつ作り直す。
import { h } from './vendor/preact.js';
import { useEffect, useMemo, useRef, useState } from './vendor/hooks.js';
import { browse, html, run, t } from './base.js';

/** そのまま作る要素。ほかは、中身だけを残す */
const KEPT = new Set(
  'p br hr h1 h2 h3 h4 h5 h6 strong b em i del s ins code pre kbd samp var sub sup blockquote ul ol li dl dt dd table thead tbody tfoot tr th td details summary div span section'.split(' '),
);
/** 中身ごと捨てる要素 */
const DROPPED = new Set('script style template iframe frame object embed form button textarea select option noscript link meta base title canvas audio source track map math svg head slot portal dialog'.split(' '));
/** 残す class。色（コードと提案）と、注意書き（> [!NOTE]）の形に使うもの */
const CLASS = /^(?:pl-[\w-]+|highlight|markdown-alert(?:-\w+)?|blob-(?:num|code)-(?:addition|deletion)|task-list-item|user-mention)$/;
/** 入れ子の深さの上限。細工した本文で、画面が止まらないように */
const DEEP = 60;

/** 開いてよいリンクなら、その URL。https と http だけ（javascript: などは、ただの文字になる） */
export function linkOf(href, base) {
  if (!href || href.startsWith('#')) return null;
  try {
    const url = new URL(href, base);
    return /^https?:$/.test(url.protocol) ? url.href : null;
  } catch {
    return null;
  }
}

const whole = (value, most) => (/^\d{1,4}$/.test(value ?? '') ? Math.min(most, Number(value)) : undefined);

/** 動かない文書の要素から、画面に作るものを決める。make は (要素の名前か部品, 属性, 子) から作るもの（試験で差し替える） */
export function rebuild(node, { base, onLink, make = h, deep = 0 }) {
  if (node.nodeType === 3) return node.data;
  if (node.nodeType !== 1) return null;
  const tag = node.localName;
  if (DROPPED.has(tag)) return null;
  const inside = () => (deep >= DEEP ? node.textContent : [...node.childNodes].map((child) => rebuild(child, { base, onLink, make, deep: deep + 1 })));
  const attribute = (name) => node.getAttribute(name);
  if (tag === 'a') {
    const url = linkOf(attribute('href'), base);
    // 見た目の文字と、行き先が違うことがある。乗せると、行き先が分かるように
    return url ? make('a', { href: url, title: url, onClick: (event) => (event.preventDefault(), onLink(url)) }, inside()) : inside();
  }
  if (tag === 'img') return make(Picture, { src: linkOf(attribute('src'), base), alt: attribute('alt') ?? '', width: whole(attribute('width'), 2000), height: whole(attribute('height'), 4000) });
  if (tag === 'video') return make(Film, { src: linkOf(attribute('src'), base) });
  if (tag === 'input') return attribute('type') === 'checkbox' ? make('input', { type: 'checkbox', checked: node.hasAttribute('checked'), disabled: true }) : null;
  if (!KEPT.has(tag)) return inside();
  const props = {};
  const kept = (attribute('class') ?? '').split(/\s+/).filter((name) => CLASS.test(name));
  if (kept.length) props.class = kept.join(' ');
  if (tag === 'details' && node.hasAttribute('open')) props.open = true;
  if (tag === 'ol' && whole(attribute('start'), 9999) !== undefined) props.start = whole(attribute('start'), 9999);
  if (tag === 'td' || tag === 'th') {
    const align = attribute('align');
    if (['left', 'center', 'right'].includes(align)) props.style = `text-align: ${align}`;
    for (const name of ['colspan', 'rowspan']) if (whole(attribute(name), 100)) props[name] = whole(attribute(name), 100);
    // 提案の行の番号
    if (whole(attribute('data-line-number'), 9999999)) props['data-line'] = attribute('data-line-number');
  }
  return make(tag, props, inside());
}

/** 本文。host は、その GitHub のホスト（/ で始まるリンクの元） */
export function Markup({ source, host, onLink = (url) => void browse(url) }) {
  const inside = useMemo(() => {
    const { body } = new DOMParser().parseFromString(source ?? '', 'text/html');
    return [...body.childNodes].map((node) => rebuild(node, { base: `https://${host}/`, onLink }));
  }, [source, host]);
  return html`<div class="markup">${inside}</div>`;
}

/** まとめて読む画像の、返事を待っているもの（URL → 受け取るもの） */
let waiting = new Map();
/** 画像と動画の中身。ページは外のサイトに触れないので、スクリプト（media.pl）に読んでもらう。GitHub が配るものだけ */
function fetchMedia(src) {
  if (!waiting.size) {
    // 続けて見えたものを、1 回で読む
    setTimeout(async () => {
      const asked = waiting;
      waiting = new Map();
      const found = await run('media', ...asked.keys()).then(JSON.parse, () => []);
      [...asked.values()].forEach((done, i) => done(found[i] ?? null));
    }, 50);
  }
  return new Promise((done) => {
    const before = waiting.get(src);
    waiting.set(src, (data) => (before?.(data), done(data)));
  });
}

/** 画像。見える所に来たら読む。読めなければ、代わりの文字と、開くリンク */
function Picture({ src, alt, width, height }) {
  const box = useRef(null);
  const [data, setData] = useState(undefined);
  /** もう出している画像。URL の ? より後（期限の付いた鍵）は、聞くたびに変わる */
  const shown = useRef(null);
  const name = src?.split('?')[0];
  useEffect(() => {
    // 出しているものは、読み直さない。前に読めなかったものは、新しい URL で読み直す
    if (!src || shown.current === name) return;
    let live = true;
    setData(undefined);
    const seen = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      seen.disconnect();
      void fetchMedia(src).then((found) => {
        if (!live) return;
        if (found) shown.current = name;
        setData(found);
      });
    });
    seen.observe(box.current);
    return () => {
      live = false;
      seen.disconnect();
    };
  }, [src]);
  if (!src) return alt;
  const inside = data
    ? html`<img src=${data} alt=${alt} width=${width} height=${height} />`
    : data === null
      ? html`<a href=${src} title=${src} onClick=${(event) => (event.preventDefault(), void browse(src))}>${alt || t('image')}</a>`
      : html`<span class="picture" style=${`width: ${width ?? 120}px; height: ${height ?? 24}px`} role="img" aria-label=${alt}></span>`;
  return html`<span ref=${box}>${inside}</span>`;
}

/** 動画。大きいので、押したら読む */
function Film({ src }) {
  const [data, setData] = useState(undefined);
  const [busy, setBusy] = useState(false);
  if (!src) return null;
  if (data) return html`<video src=${data} controls></video>`;
  const play = async () => {
    setBusy(true);
    const found = await fetchMedia(src);
    setBusy(false);
    // 大きすぎるものは、ブラウザーで
    if (found) setData(found);
    else void browse(src);
  };
  return html`<button type="button" tabindex="0" class="button small" disabled=${busy} onClick=${play}>${busy ? t('working') : t('play-video')}</button>`;
}
