// GitHub に書き込むときの部品。書き込みは、どれも押したときだけで、write.pl が送る
import { useEffect, useLayoutEffect, useRef, useState } from './vendor/hooks.js';
import { html, keep, keepRow, kept, load, run, t } from './base.js';
import { Area, Button, IconButton, Menu } from './parts.js';

/** 画面の下に、しばらく出す知らせ。failed なら、閉じるまで出しておく */
let show = () => {};
export const tell = (text, failed = false) => show({ text, failed });
export function Notices() {
  const [now, setNow] = useState(null);
  show = setNow;
  useEffect(() => {
    if (!now || now.failed) return;
    const timer = setTimeout(() => setNow(null), 4000);
    return () => clearTimeout(timer);
  }, [now]);
  return now && html`<div class=${`notice ${now.failed ? 'error' : ''}`} role=${now.failed ? 'alert' : 'status'}><span>${now.text}</span><${IconButton} icon="close" size=${12} label=${t('close')} onClick=${() => setNow(null)} /></div>`;
}

/** 書き込む。place は { host, repo }。失敗は、理由を持って投げる。済んだら、画面を読み直す */
export const writer = ({ host, repo }, reload) => async (act, fields) => {
  const said = JSON.parse(await run('write', JSON.stringify({ act, host, repo, ...fields })));
  await reload?.();
  return said;
};
/** 印を付けるだけの、小さな書き込み。失敗は、画面の下に出す */
export const lightly = (promise) => promise.catch((e) => tell(e.message, true));

/** 覚えてあるものを読む。[値, 替える（画面だけ）, 読み終えたか]。join は、読み終わる前に替わっていたときの合わせ方 */
function useRead(name, first, join = (read) => read) {
  const [value, setValue] = useState(first);
  const [ready, setReady] = useState(!name);
  useEffect(() => {
    if (!name) return;
    let live = true;
    setReady(false);
    void kept(name)
      .then((read) => live && setValue((now) => join(read ?? first, now)), () => {})
      .then(() => live && setReady(true));
    return () => (live = false);
  }, [name]);
  return [value, setValue, ready];
}
const lost = (e) => tell(e.message, true);
/** スクリプトの側に覚えておく値。送るまで、アプリを閉じても残る。[値, 変える, 読み終えたか]。name が無ければ、覚えない */
export function useKept(name, first) {
  const [value, setValue, ready] = useRead(name, first);
  const change = (next) => {
    setValue(next);
    if (name) void keep(name, next).catch(lost);
  };
  return [value, change, ready];
}
/** スクリプトの側に覚えておく並び。どれも id を持つ。[並び, 1 つを足す・替える・外す（id, 値か null）, 読み終えたか] */
export function useRows(name) {
  const [rows, setRows, ready] = useRead(name, [], (read, now) => [...read.filter(({ id }) => !now.some((one) => one.id === id)), ...now]);
  const set = (id, row) => {
    setRows((all) => (!row ? all.filter((one) => one.id !== id) : all.some((one) => one.id === id) ? all.map((one) => (one.id === id ? row : one)) : [...all, row]));
    void keepRow(name, id, row).catch(lost);
  };
  return [rows, set, ready];
}

/** 検索の欄の文。打ち終わるのを少し待って、onTyped に渡す。[文, 打ったとき] */
export function useTyping(typed, onTyped) {
  const [typing, setTyping] = useState(typed);
  /** 渡し終えた文 */
  const given = useRef(typed);
  const give = useRef(onTyped);
  give.current = onTyped;
  // 保存した表示を選んだときなど、ほかの所で替わったとき。自分が渡したものなら、その間に打った続きを消さない
  useEffect(() => {
    if (typed === given.current) return;
    given.current = typed;
    setTyping(typed);
  }, [typed]);
  useEffect(() => {
    const timer = setTimeout(() => {
      if (typing === given.current) return;
      given.current = typing;
      give.current(typing);
    }, 500);
    return () => clearTimeout(timer);
  }, [typing]);
  return [typing, setTyping];
}

const FACES = { THUMBS_UP: '👍', THUMBS_DOWN: '👎', LAUGH: '😄', HOORAY: '🎉', CONFUSED: '😕', HEART: '❤️', ROCKET: '🚀', EYES: '👀' };
const react = (one, write, content, on) => lightly(write('react', { id: one.id, content, on }));
/** 反応を付けるメニュー */
export function React({ one, write }) {
  const mine = (content) => !!one.reactionGroups?.find((group) => group.content === content)?.viewerHasReacted;
  return one.viewerCanReact && html`<${Menu} label=${t('react')} icon="smile" items=${Object.entries(FACES).map(([content, face]) => ({ label: `${face} ${t(`face-${content.toLowerCase()}`)}`, selected: mine(content), onClick: () => void react(one, write, content, !mine(content)) }))} />`;
}
/** 付いている反応。押すと、付ける・外す */
export function Reactions({ one, write }) {
  const [busy, setBusy] = useState(false);
  const shown = (one.reactionGroups ?? []).filter(({ reactors }) => reactors.totalCount);
  const press = async (content, on) => {
    setBusy(true);
    await react(one, write, content, on);
    setBusy(false);
  };
  return shown.length > 0 && html`<div class="reactions">${shown.map(({ content, viewerHasReacted, reactors }) => html`<button key=${content} type="button" tabindex="0" class="reaction" aria-label=${`${t(`face-${content.toLowerCase()}`)} ${reactors.totalCount}`} aria-pressed=${!!viewerHasReacted} disabled=${busy || !write || !one.viewerCanReact} onClick=${() => press(content, !viewerHasReacted)}>${FACES[content]} ${reactors.totalCount}</button>`)}</div>`;
}

/** 貼り付けられる画像 */
const IMAGES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];
/** 1 回に渡す長さ（4 の倍数）。コマンドの引数は、全部で 1 MB まで */
const PIECE = 500_000;
/** 貼り付けた画像を手元に置き、文の中に書くものを返す。GitHub に送るのは、文を送るときの write.pl */
async function attach(file) {
  const name = `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
  const bytes = await new Promise((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => done(reader.result.replace(/^[^,]*,/, ''));
    reader.onerror = () => fail(reader.error);
    reader.readAsDataURL(file);
  });
  for (let at = 0; at * PIECE < bytes.length; at++) await run('attach', name, file.type, at, bytes.slice(at * PIECE, (at + 1) * PIECE));
  return `![${t('image')}](attached:${name})\n`;
}

/** カーソルの前にある、補う言葉。{ mark: @ か #, typed, start }。番号を打っているとき（#1168）は、補わない（違う番号に替わる） */
export function wordAt(text, caret) {
  const found = /(?:^|[\s(（])([@#])([\w-]{0,39}|[^\s@#]{0,30})$/.exec(text.slice(0, caret));
  if (!found || (found[1] === '#' && /^\d+$/.test(found[2]))) return null;
  return { mark: found[1], typed: found[2], start: caret - found[2].length - 1 };
}

/** 補う候補の一覧。まわりの枠で切れないように、一番上に出す */
function Complete({ area, rows, at, onPick }) {
  const list = useRef(null);
  useLayoutEffect(() => {
    const { left, top, bottom } = area().getBoundingClientRect();
    const box = list.current;
    if (!box.matches(':popover-open')) box.showPopover();
    box.style.left = `${Math.max(12, Math.min(left, innerWidth - box.offsetWidth - 12))}px`;
    // 下に入らなければ、上に
    box.style.top = `${bottom + 4 + box.offsetHeight < innerHeight ? bottom + 4 : Math.max(4, top - box.offsetHeight - 4)}px`;
  }, [rows]);
  useEffect(() => void list.current.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' }), [at]);
  return html`<ul ref=${list} class="complete" popover="manual" role="listbox">${rows.map((row, i) => html`<li key=${row.value}><button type="button" role="option" aria-selected=${i === at} onMouseDown=${(event) => event.preventDefault()} onClick=${() => onPick(row)}><b>${row.title}</b> <span class="muted">${row.detail}</span></button></li>`)}</ul>`;
}

/**
 * 書く欄。@ で人、# で Issue と PR を補い、画像を貼り付けられる。書きかけは、name で覚え、送るまで残る（アプリを閉じても）。
 * onSend(文, 覚えた名前) は送ること。名前は、送り終えたら消すように、write.pl に渡す（forget）。失敗したら、書いたものを残して、理由を出す。
 * insert は { label, text } で、行の頭に入れられる決まった文。hand（ref）には、同じことをする put(文) を入れておく。
 * own は [文, 変える, 読み終えたか] で、文をほかの所で覚えるとき（送り終えたら消すのも、そちら）。empty は、空でも送れるか。
 */
export function Writer({ name, own, place, submit, hint, first = '', onSend, onCancel, insert, children, autofocus, empty = false, disabled = false, hand, rows = '3' }) {
  const mine = useKept(name, first);
  const [text, setText, ready = true] = own ?? mine;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [found, setFound] = useState(null);
  const [at, setAt] = useState(0);
  const [reading, setReading] = useState(false);
  const box = useRef(null);
  const live = useRef(true);
  useEffect(() => () => void (live.current = false), []);
  const area = () => box.current.querySelector('textarea');
  // 覚えていたものを読み終わるまでは打てないので、その後に
  useEffect(() => void (ready && autofocus && area().focus()), [ready]);
  /** 補う候補を探す。打ち終わるのを、少し待つ */
  const asking = useRef(0);
  const look = async (value) => {
    const turn = ++asking.current;
    const word = wordAt(value, area().selectionStart);
    if (!word || !place) return setFound(null);
    await new Promise((done) => setTimeout(done, 200));
    if (turn !== asking.current) return;
    const { said } = await load(300, 'complete', place.host, place.repo, word.mark, word.typed);
    if (turn !== asking.current || !live.current) return;
    const { mentionableUsers, issues } = { ...said?.data?.repository, ...said?.data };
    const rows = word.mark === '@' ? (mentionableUsers?.nodes ?? []).map(({ login, name }) => ({ value: `@${login}`, title: login, detail: name })) : (issues?.nodes ?? []).filter(({ number }) => number).map(({ number, title }) => ({ value: `#${number}`, title: `#${number}`, detail: title }));
    setFound(rows.length ? { ...word, rows } : null);
    setAt(0);
  };
  const change = (value) => {
    setText(value);
    void look(value);
  };
  /** カーソルが、候補を出した言葉から離れていれば、候補を閉じる（離れたまま選ぶと、間の文が消える） */
  const still = () => {
    const word = found && wordAt(area().value, area().selectionStart);
    if (word && word.start === found.start && word.mark === found.mark) return true;
    asking.current++;
    setFound(null);
    return false;
  };
  /** start（無ければカーソル）からカーソルまでを、words に替えて、続きを打てるようにする。候補は探さない */
  const put = (words, start = area().selectionStart) => {
    const one = area();
    asking.current++;
    setFound(null);
    setText(`${one.value.slice(0, start)}${words}${one.value.slice(one.selectionEnd)}`);
    // 書き換わった後に
    requestAnimationFrame(() => {
      one.focus();
      one.setSelectionRange(start + words.length, start + words.length);
    });
  };
  /** 行の頭に入れる。前に文があれば、行を変えてから */
  const putLine = (words) => put(`${/[^\n]$/.test(area().value.slice(0, area().selectionStart)) ? '\n' : ''}${words}`);
  if (hand) hand.current = { put: putLine };
  const pick = (row) => still() && put(`${row.value} `, found.start);
  const paste = async (event) => {
    const files = [...(event.clipboardData?.files ?? [])].filter(({ type }) => IMAGES.includes(type));
    // 表計算のセルのように、文字もあれば、文字のほう。画像のコピーには、その URL が付いてくる
    const words = event.clipboardData?.getData('text/plain').trim() ?? '';
    if (!files.length || (words && !/^https?:\S+$/.test(words))) return;
    event.preventDefault();
    setReading(true);
    setError('');
    try {
      for (const file of files) put(await attach(file));
    } catch (e) {
      setError(e.message);
    }
    setReading(false);
  };
  const stopped = busy || reading || disabled || !ready || (!empty && !text.trim());
  const send = async () => {
    if (stopped) return;
    setBusy(true);
    setError('');
    try {
      await onSend(text, name ? [name] : []);
      if (!own) setText('');
    } catch (e) {
      setError(e.message);
      // 送っている間に、ほかのタブへ移っていたら、ここに出しても見えない
      if (!live.current) tell(e.message, true);
    }
    setBusy(false);
  };
  const onKeyDown = (event) => {
    // 日本語の変換を決める Enter では、選ばない・送らない。WebKit は、変換を終えた後に届けるので、番号（229）でも見る
    if (event.isComposing || event.keyCode === 229) return;
    if (found && ['ArrowDown', 'ArrowUp', 'Enter', 'Tab', 'Escape'].includes(event.key) && still()) {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (step) setAt((at + step + found.rows.length) % found.rows.length);
      else if (event.key === 'Escape') setFound(null);
      else pick(found.rows[at]);
      event.preventDefault();
      event.stopPropagation();
    } else if (event.key === 'Enter' && event.metaKey) {
      event.preventDefault();
      void send();
    } else if (event.key === 'Escape' && onCancel && !text.trim()) onCancel();
  };
  return html`
    <div class="writer" ref=${box} onKeyDown=${onKeyDown} onKeyUp=${() => found && still()} onClick=${() => found && still()} onPaste=${paste}>
      <${Area} value=${text} onInput=${change} disabled=${busy || !ready} placeholder=${hint} aria-label=${hint} rows=${rows} />
      ${found && html`<${Complete} area=${area} rows=${found.rows} at=${at} onPick=${pick} />`}
      ${children}
      ${error && html`<p class="error" role="alert">${error}</p>`}
      <div class="actions">
        <${Button} primary small label=${busy || reading ? t('working') : submit} disabled=${stopped} onClick=${send} />
        ${insert && html`<${Button} small label=${insert.label} disabled=${busy} onClick=${() => putLine(insert.text)} />`}
        ${onCancel && html`<${Button} small label=${t('cancel')} disabled=${busy} onClick=${onCancel} />`}
      </div>
    </div>
  `;
}
