// ページの中で動く道具。ページのスクリプトからは見えない世界（WKContentWorld）に入れるので、ページは、ここを読めず、変えられない。
// ページの文字と属性は信用しない。集めて返すだけで、動かさない。人に見せる文は、ここで作らない。
// 場所は、見えている範囲の左上から、ページ（CSS）の px。2 本の指で広げていれば、その倍率（visualViewport.scale）を掛けたもの。
// 失敗は、理由の名前を投げる（Rust の browser::Miss）。
globalThis.kit ??= (() => {
  /** 番号 → 要素。番号（e12）は、ページを読み直すまで同じ要素を指す */
  const elements = new Map();
  const numbers = new WeakMap();
  let last = 0;
  /** 離されたキーの数 */
  let released = 0;
  addEventListener('keyup', () => released++, true);
  // 乗せたリンクの行き先を、変わったときだけ知らせる
  let over = '';
  const hover = (link) => {
    if (link === over) return;
    over = link;
    // 長すぎるものは、途中で切ると別の URL になるので、知らせない
    webkit.messageHandlers.kit?.postMessage(link.length > 8000 ? '' : link);
  };
  // ページが作った、うその出来事では動かない
  addEventListener('mouseover', (event) => event.isTrusted && hover(event.composedPath().find((el) => el.localName === 'a' && el.href)?.href?.toString() ?? ''), { capture: true, passive: true });
  document.addEventListener('mouseleave', (event) => event.isTrusted && hover(''));
  /** 利用者が、何か打った。送ったかは分からないので、ページを読み直すまで、打ちかけがあるとみなす */
  let typed = false;
  addEventListener('input', ({ isTrusted }) => void (typed ||= isTrusted), true);
  // 枠の中で打ったことは、ここには届かない。入ったら、打ったとみなす
  addEventListener('blur', () => void (typed ||= document.activeElement?.localName === 'iframe'));
  /** ページで起きたエラーと、console に出たもの（console.js を入れた後だけ）。新しい 200 件 */
  const logged = [];
  const log = (text) => {
    logged.push(String(text).slice(0, 2000));
    if (logged.length > 200) logged.shift();
  };
  addEventListener('kit-log', ({ detail }) => log(detail));
  // 画像などを読み込めなかったことも、エラーとして届く
  addEventListener('error', ({ target, message, filename, lineno }) => log(target?.localName ? `[error] could not load ${target.src ?? target.href ?? target.localName}` : `[error] ${message} (${filename}:${lineno})`), true);
  addEventListener('unhandledrejection', ({ reason }) => log(`[error] unhandled rejection: ${reason?.message ?? reason ?? ''}`));
  const ref = (el) => {
    if (!numbers.has(el)) {
      numbers.set(el, ++last);
      elements.set(last, new WeakRef(el));
    }
    return `e${numbers.get(el)}`;
  };
  const squeeze = (text, most = 200) => {
    const one = String(text ?? '').replace(/\s+/g, ' ').trim();
    return one.length > most ? `${one.slice(0, most)}…` : one;
  };
  const visible = (el) => el.checkVisibility({ opacityProperty: true, visibilityProperty: true });

  /** 中の枠（iframe）にあるものも、一番外から見た場所にする。 */
  function box(el) {
    let { x, y, width, height } = el.getBoundingClientRect();
    for (let frame = el.ownerDocument.defaultView?.frameElement; frame; frame = frame.ownerDocument.defaultView?.frameElement) {
      const outer = frame.getBoundingClientRect();
      x += outer.x + frame.clientLeft;
      y += outer.y + frame.clientTop;
    }
    const { scale } = visualViewport;
    return { x: x * scale, y: y * scale, width: width * scale, height: height * scale };
  }
  /** その場所が、見えているか */
  const seen = (x, y) => x >= 0 && y >= 0 && x <= innerWidth * visualViewport.scale && y <= innerHeight * visualViewport.scale;

  const middleOf = (el) => {
    const { x, y, width, height } = box(el);
    return { x: x + width / 2, y: y + height / 2 };
  };

  /** その場所の、一番上の要素。shadow DOM と、同じサイトの枠の中も見る。 */
  function at(x, y) {
    let [from, el] = [document, null];
    [x, y] = [x / visualViewport.scale, y / visualViewport.scale];
    while (from) {
      const next = from.elementFromPoint(x, y);
      if (!next || next === el) break;
      el = next;
      if (el.shadowRoot) from = el.shadowRoot;
      else if (el.tagName === 'IFRAME' && el.contentDocument) {
        const outer = el.getBoundingClientRect();
        [x, y, from] = [x - outer.x - el.clientLeft, y - outer.y - el.clientTop, el.contentDocument];
      } else break;
    }
    return el;
  }

  const TYPES = { checkbox: 'checkbox', radio: 'radio', range: 'slider', button: 'button', submit: 'button', reset: 'button', image: 'button', file: 'file', hidden: null };
  const TAGS = { BUTTON: 'button', SUMMARY: 'button', SELECT: 'combobox', TEXTAREA: 'textbox', IMG: 'image', NAV: 'navigation', MAIN: 'main', DIALOG: 'dialog', FORM: 'form', UL: 'list', OL: 'list', LI: 'listitem', TABLE: 'table', TR: 'row', TD: 'cell', TH: 'cell', IFRAME: 'iframe', VIDEO: 'video', AUDIO: 'audio', CANVAS: 'canvas' };
  /** 押したり打ったりできるもの。番号を付けて出す */
  const USABLE = new Set(['link', 'button', 'textbox', 'searchbox', 'combobox', 'checkbox', 'radio', 'switch', 'slider', 'spinbutton', 'file', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'treeitem', 'clickable', 'canvas', 'video', 'audio']);
  /** 名前は付けず、中を字下げして出すもの */
  const HOLDERS = new Set(['navigation', 'main', 'dialog', 'alertdialog', 'form', 'list', 'listitem', 'table', 'row', 'cell', 'menu', 'tablist', 'tree', 'listbox', 'radiogroup', 'group', 'region', 'iframe']);

  function role(el) {
    const written = el.getAttribute('role')?.trim().split(/\s+/)[0];
    if (written && written !== 'presentation' && written !== 'none') return written;
    if (el.tagName === 'A') return el.hasAttribute('href') ? 'link' : null;
    if (el.tagName === 'INPUT') return el.type in TYPES ? TYPES[el.type] : 'textbox';
    if (/^H[1-6]$/.test(el.tagName)) return 'heading';
    if (el.isContentEditable && !el.parentElement?.isContentEditable) return 'textbox';
    return TAGS[el.tagName] ?? (el.hasAttribute('onclick') || el.tabIndex >= 0 ? 'clickable' : null);
  }

  /** 読み上げの名前。 */
  function name(el, what = role(el)) {
    const by = el.getAttribute('aria-labelledby')?.split(/\s+/).map((id) => el.getRootNode().getElementById?.(id)?.textContent);
    const written = by?.filter(Boolean).join(' ') || el.getAttribute('aria-label');
    if (written) return squeeze(written);
    if (el.labels?.length) return squeeze([...el.labels].map((label) => label.innerText).join(' '));
    if (el.tagName === 'INPUT' && TYPES[el.type] === 'button') return squeeze(el.value || el.alt || el.type);
    const own = ['textbox', 'combobox', 'slider', 'file', 'searchbox', 'spinbutton'].includes(what) ? '' : el.innerText;
    return squeeze(own || el.getAttribute('alt') || el.getAttribute('placeholder') || el.title || el.querySelector?.('img[alt], svg title')?.getAttribute?.('alt') || el.name);
  }

  /** 使える要素の、名前の後ろに出すもの。 */
  function details(el, what) {
    const more = [];
    if (el.disabled || el.getAttribute('aria-disabled') === 'true') more.push('disabled');
    if (el.checked || el.getAttribute('aria-checked') === 'true') more.push('checked');
    if (el.getAttribute('aria-selected') === 'true') more.push('selected');
    const open = el.getAttribute('aria-expanded');
    if (open) more.push(open === 'true' ? 'expanded' : 'collapsed');
    if (el.getRootNode().activeElement === el) more.push('focused');
    const marks = more.length ? ` [${more.join('] [')}]` : '';
    if (what === 'link') return `${marks} -> ${squeeze(el.getAttribute('href'))}`;
    if (el.tagName === 'SELECT') return `${marks} = ${JSON.stringify(squeeze(el.selectedOptions[0]?.label))} (${squeeze([...el.options].map((one) => one.label).join(' | '), 400)})`;
    if (what === 'textbox' || what === 'searchbox') {
      const text = 'value' in el ? el.value : el.innerText;
      // 打ってあるパスワードは出さない
      if (text) return `${marks} = ${el.type === 'password' ? '•••' : JSON.stringify(squeeze(text))}`;
    }
    return marks;
  }

  /** 中を 1 行の文字にまとめてよいか（押せるものや、並びが入っていない）。 */
  const PARTS = 'a[href], button, input, select, textarea, summary, img[alt], h1, h2, h3, h4, h5, h6, li, tr, iframe, video, audio, canvas, dialog, [role], [tabindex], [onclick], [contenteditable]';
  const SKIPPED = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'HEAD', 'LINK', 'META', 'SVG', 'BR', 'HR']);

  /** 見えているものを、字下げした文字にする。押せるものには番号（[e12]）が付く。most 文字を超えたら、そこまで。 */
  function outline(target, most = 20000) {
    const lines = [];
    let [size, cut] = [0, false];
    const put = (depth, text) => {
      size += depth * 2 + text.length + 3;
      cut ||= size > most;
      if (!cut) lines.push(`${'  '.repeat(depth)}- ${text}`);
    };
    const words = (depth, text) => {
      for (const line of text.split('\n')) if (line.trim()) put(depth, squeeze(line, 1000));
    };
    const inside = (el, depth) => {
      const frame = el.tagName === 'IFRAME' && el.contentDocument?.body;
      const nodes = frame ? [frame] : el.shadowRoot ? el.shadowRoot.childNodes : el.tagName === 'SLOT' && el.assignedNodes().length ? el.assignedNodes({ flatten: true }) : el.childNodes;
      for (const node of nodes) walk(node, depth);
    };
    const walk = (node, depth) => {
      if (cut) return;
      if (node.nodeType === Node.TEXT_NODE) return words(depth, node.data);
      if (node.nodeType !== Node.ELEMENT_NODE || SKIPPED.has(node.tagName.toUpperCase()) || node.getAttribute('aria-hidden') === 'true') return;
      // display: contents の要素は、見えないとみなされるが、中は見える
      if (!visible(node) && getComputedStyle(node).display !== 'contents') return;
      const what = role(node);
      if (USABLE.has(what)) {
        put(depth, `${what} ${JSON.stringify(name(node, what))} [${ref(node)}]${details(node, what)}`);
        // 押せる札の中に、別のボタンがあることがある
        if (what === 'clickable' && node.querySelector(PARTS)) inside(node, depth + 1);
        return;
      }
      if (what === 'heading') return put(depth, `heading ${JSON.stringify(name(node, what))}`);
      if (what === 'image') return void (node.alt && put(depth, `image ${JSON.stringify(squeeze(node.alt))}`));
      if (HOLDERS.has(what)) {
        const before = lines.length;
        const label = squeeze(node.getAttribute('aria-label') ?? '');
        put(depth, label ? `${what} ${JSON.stringify(label)}` : what);
        inside(node, depth + 1);
        // 中に何も無ければ、出さない。文字が 1 行だけなら、1 行にまとめる
        if (lines.length === before + 1) lines.pop();
        else if (lines.length === before + 2 && !lines[before + 1].includes(' [e')) lines.splice(before, 2, `${lines[before]}: ${lines[before + 1].trim().slice(2)}`);
        return;
      }
      if (!node.shadowRoot && node.tagName !== 'SLOT' && !node.querySelector(PARTS) && !node.querySelector('slot')) return words(depth, node.innerText ?? '');
      inside(node, depth);
    };
    walk(target ? find(target) : (document.body ?? document.documentElement), 0);
    return { text: lines.join('\n'), cut };
  }

  /** 番号（e12）・場所（120,40）・見えている名前（text=送信）・CSS のセレクターの、どれかが指す要素。 */
  function find(target) {
    const number = /^e(\d+)$/.exec(target)?.[1];
    if (number) {
      const el = elements.get(Number(number))?.deref();
      if (!el?.isConnected) throw 'gone';
      return el;
    }
    const point = /^(\d+(?:\.\d+)?),(\d+(?:\.\d+)?)$/.exec(target);
    const text = /^text=(.+)$/s.exec(target)?.[1];
    let el = null;
    if (point) el = at(Number(point[1]), Number(point[2]));
    else if (text) el = named(text);
    else {
      try {
        el = document.querySelector(target);
      } catch {
        throw 'selector';
      }
    }
    if (!el) throw 'none';
    return el;
  }

  /** その文字の要素。同じ文字のもの、使えるもの、中のほうのものを先にする。 */
  function named(text) {
    const wanted = squeeze(text);
    const all = [...document.querySelectorAll('body *')].filter((el) => !SKIPPED.has(el.tagName) && visible(el));
    const usable = all.filter((el) => USABLE.has(role(el)));
    const matches = (part) => (el) => (part ? name(el).includes(wanted) : name(el) === wanted);
    return usable.find(matches(false)) ?? usable.find(matches(true)) ?? all.findLast((el) => squeeze(el.innerText, 1000) === wanted) ?? all.findLast((el) => squeeze(el.innerText, 1000).includes(wanted)) ?? null;
  }

  /** 要素だけを指す、CSS のセレクター。 */
  function selector(el) {
    const root = el.getRootNode();
    const only = (text) => root.querySelectorAll(text).length === 1;
    const parts = [];
    for (let one = el; one && one.nodeType === Node.ELEMENT_NODE; one = one.parentElement) {
      const id = one.id && `#${CSS.escape(one.id)}`;
      if (id && only(id)) {
        parts.unshift(id);
        break;
      }
      const tag = one.localName;
      const same = [...(one.parentElement?.children ?? [])].filter((other) => other.localName === tag);
      parts.unshift(same.length > 1 ? `${tag}:nth-of-type(${same.indexOf(one) + 1})` : tag);
      if (only(parts.join(' > '))) break;
    }
    return parts.join(' > ');
  }

  /** 画面で見せる、要素の短い呼び方（button#go.primary）。 */
  const label = (el) => squeeze(`${el.localName}${el.id ? `#${el.id}` : ''}${[...el.classList].slice(0, 3).map((one) => `.${one}`).join('')}`, 60);
  const spot = (el) => ({ ref: ref(el), label: label(el), box: box(el) });

  const STYLES = ['color', 'background-color', 'font-family', 'font-size', 'font-weight', 'line-height', 'text-align', 'display', 'position', 'gap', 'width', 'height', 'margin', 'padding', 'border', 'border-radius', 'opacity'];
  const DULL = new Set(['none', 'normal', 'static', 'auto', '0px', 'rgba(0, 0, 0, 0)', 'start', '1']);
  /** 要素の、エージェントに渡すこと。中の HTML は、長ければ途中まで。 */
  function describe(target) {
    const el = find(target);
    const style = getComputedStyle(el);
    const styles = STYLES.map((name) => [name, style.getPropertyValue(name)]).filter(([, value]) => value && !DULL.has(value) && !/^0px none/.test(value));
    const copy = el.cloneNode(true);
    for (const one of [copy, ...copy.querySelectorAll('*')]) {
      if (one.type === 'password') one.removeAttribute('value');
      // 埋め込んだ画像などは、文字にすると長いだけ
      for (const { name, value } of [...(one.attributes ?? [])]) if (value.length > 300) one.setAttribute(name, `${value.slice(0, 60)}…`);
    }
    const html = copy.outerHTML;
    return { ...spot(el), selector: selector(el), role: role(el) ?? '', name: name(el), text: squeeze(el.innerText, 500), html: html.length > 3000 ? `${html.slice(0, 3000)}…` : html, styles: Object.fromEntries(styles) };
  }

  /** 押すと、一覧や、日付や色を選ぶ macOS の画面が出るもの */
  const PICKERS = new Set(['date', 'time', 'datetime-local', 'month', 'week', 'color']);
  const native = (el) => (el.closest('select') ? !el.closest('select').multiple && el.closest('select').size < 2 : el.localName === 'input' && PICKERS.has(el.type));

  /** キーを受け取る要素。shadow DOM と、同じサイトの枠の中も見る。 */
  function active() {
    let el = document.activeElement;
    for (let next; (next = el?.shadowRoot?.activeElement ?? el?.contentDocument?.activeElement); ) el = next;
    return el ?? document.body;
  }

  /** 押す所を見える所に出し、その真ん中を返す。ほかのものに隠れていれば、隠しているもの。 */
  async function aim(target) {
    const point = /^(\d+(?:\.\d+)?),(\d+(?:\.\d+)?)$/.exec(target);
    if (point) return { x: Number(point[1]), y: Number(point[2]), ...spot(find(target)), native: native(find(target)) };
    const el = find(target);
    if (!visible(el)) throw 'hidden';
    const { x, y, width, height } = box(el);
    if (!seen(x, y) || !seen(x + width, y + height)) {
      el.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' });
      await new Promise((done) => setTimeout(done, 50));
    }
    const middle = middleOf(el);
    const top = at(middle.x, middle.y);
    // 中のものか、外の札（label）でも、押したことは届く
    const reaches = top && (el.contains(top) || top.contains(el) || top.closest?.('label')?.control === el || top.getRootNode().host === el);
    return { ...middle, ...spot(el), over: reaches || !top ? null : label(top), native: native(el) };
  }

  /** つかむ所と運ぶ先。どちらも見えるように出してから、場所を測る。 */
  async function drag(from, to) {
    const end = await aim(to);
    const start = await aim(from);
    // つかむ所を出したことで、運ぶ先が動いている
    const now = /^\d+(\.\d+)?,/.test(to) ? end : { ...end, ...middleOf(find(end.ref)) };
    if (!seen(now.x, now.y)) throw 'far';
    return { from: start, to: now };
  }

  /** 打ち込めるように、フォーカスを移し、中を選ぶ（all）か、終わりに置く。打って入れるものでなければ、値を直に入れて false を返す。 */
  function ready(target, text, all) {
    const el = target ? find(target) : (document.activeElement ?? document.body);
    if (el.disabled || el.readOnly) throw 'disabled';
    el.focus();
    if (el.isContentEditable) {
      const range = document.createRange();
      range.selectNodeContents(el);
      if (!all) range.collapse(false);
      const chosen = getSelection();
      chosen.removeAllRanges();
      chosen.addRange(range);
      return true;
    }
    if (el.tagName !== 'INPUT' && el.tagName !== 'TEXTAREA') throw 'untypable';
    if (['date', 'time', 'datetime-local', 'month', 'week', 'color', 'range', 'number'].includes(el.type)) {
      set(el, all ? text : el.value + text);
      return false;
    }
    if (el.tagName === 'INPUT' && el.type in TYPES) throw 'untypable';
    if (all) el.select();
    else el.setSelectionRange(el.value.length, el.value.length);
    return true;
  }

  /** React などが見張っている値も、打ったときと同じに変える。 */
  function set(el, value) {
    typed = true;
    const own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value');
    own.set.call(el, value);
    for (const type of ['input', 'change']) el.dispatchEvent(new Event(type, { bubbles: true, composed: true }));
  }

  /** 一覧から選ぶ（値か、見えている名前で）か、チェックを付ける・外す（on・off）。 */
  function choose(target, value) {
    const el = find(target);
    if (el.disabled) throw 'disabled';
    if (el.tagName === 'SELECT') {
      const all = [...el.options];
      const found = all.find((one) => one.value === value) ?? all.find((one) => squeeze(one.label) === squeeze(value));
      if (!found) throw 'option';
      return set(el, found.value);
    }
    const now = el.checked ?? el.getAttribute('aria-checked') === 'true';
    if (!['on', 'off'].includes(value) || !['checkbox', 'radio', 'switch'].includes(role(el))) throw 'option';
    typed = true;
    if (now !== (value === 'on')) el.click();
  }

  /** その場所にある、送れるものを送る。target が無ければ、ページの全体。 */
  function scroll(target, x, y) {
    let el = target ? find(target) : null;
    while (el && !((x && el.scrollWidth > el.clientWidth) || (y && el.scrollHeight > el.clientHeight && !/visible|hidden|clip/.test(getComputedStyle(el).overflowY)))) el = el.parentElement;
    (el && el !== document.body && el !== document.documentElement ? el : window).scrollBy({ left: x, top: y, behavior: 'instant' });
    return { x: scrollX, y: scrollY, height: document.documentElement.scrollHeight };
  }

  /** 続いた文字とみなさない区切り */
  const BLOCKS = 'address, article, aside, blockquote, button, dd, div, dl, dt, fieldset, figcaption, figure, footer, form, h1, h2, h3, h4, h5, h6, header, label, li, main, nav, ol, option, p, pre, section, table, td, th, tr, ul, body';
  const SHOWN = { 'kit-found': 'background: #ffe08a; color: #000', 'kit-now': 'background: #ff9632; color: #000' };
  let found = { text: '', all: [], now: 0 };
  /** 囲んでいるボタン。WebKit は、ボタンの中の文字には色を付けない。属性を変えると、ページに気づかれるので、動きとして付ける */
  let rings = [];
  function ring(all, now) {
    rings.forEach((one) => one.cancel());
    rings = all.flatMap((range, i) => {
      const line = `3px solid ${i === now ? '#ff9632' : '#ffe08a'}`;
      const button = range.startContainer.parentElement?.closest('button');
      return button ? [button.animate({ outline: [line, line] }, { duration: 1, fill: 'forwards' })] : [];
    });
  }
  /** 見えている文字から、text の場所を全部探す（Range の並び）。大文字と小文字は、分けない。 */
  function search(text) {
    const nodes = [];
    let [whole, last] = ['', null];
    for (const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); walker.nextNode(); ) {
      const node = walker.currentNode;
      const block = node.parentElement?.closest(BLOCKS);
      if (!node.data.trim() || SKIPPED.has(node.parentElement.tagName) || !visible(node.parentElement)) continue;
      if (block !== last) whole += '\n';
      last = block;
      nodes.push({ node, from: whole.length });
      // 長さの変わる小文字（İ など）で、場所をずらさない
      whole += node.data.replace(/./gsu, (one) => (one.toLowerCase().length === one.length ? one.toLowerCase() : one));
    }
    const all = [];
    const place = (index) => {
      const { node, from } = nodes.findLast((one) => one.from <= index);
      return [node, Math.min(index - from, node.length)];
    };
    const wanted = text.toLowerCase();
    for (let index = whole.indexOf(wanted); index >= 0 && all.length < 1000; index = whole.indexOf(wanted, index + wanted.length)) {
      const range = document.createRange();
      range.setStart(...place(index));
      const [node, offset] = place(index + wanted.length - 1);
      range.setEnd(node, Math.min(offset + 1, node.length));
      all.push(range);
    }
    return all;
  }
  /** 探して、色を付ける。turn は、次（1）か前（-1）へ動く数。0 なら、見えている所から。空なら、やめる。 */
  function seek(text, turn) {
    if (text !== found.text || !turn) {
      const all = text ? search(text) : [];
      const now = all.findIndex((range) => range.getBoundingClientRect().bottom > 0);
      found = { text, all, now: Math.max(0, now) };
    } else if (found.all.length) found.now = (found.now + turn + found.all.length) % found.all.length;
    const { all, now } = found;
    const colors = globalThis.CSS?.highlights;
    if (colors) {
      if (!colors.has('kit-found')) {
        const sheet = new CSSStyleSheet();
        sheet.replaceSync(Object.entries(SHOWN).map(([name, style]) => `::highlight(${name}) { ${style} }`).join(' '));
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
      }
      colors.set('kit-found', new Highlight(...all));
      colors.set('kit-now', Object.assign(new Highlight(...all.slice(now, now + 1)), { priority: 1 }));
      ring(all, now);
    }
    const range = all[now];
    if (range) {
      const { top, bottom } = range.getBoundingClientRect();
      if (top < 0 || bottom > innerHeight) range.startContainer.parentElement.scrollIntoView({ block: 'center', behavior: 'instant' });
      // 色を付けられない WebKit（macOS 14.1 まで）では、選んで見せる
      if (!colors) getSelection().setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset);
    }
    return { count: all.length, index: all.length ? now + 1 : 0 };
  }

  /** 待っているもの（どれも、書いたものだけを見る）が、全部そろったか。 */
  function settled({ selector: css, text, gone, url }) {
    const seen = (check) => {
      try {
        return check();
      } catch (e) {
        if (e === 'selector') throw e;
        return false;
      }
    };
    const has = (words) => (document.body?.innerText ?? '').includes(words);
    const some = css || text || gone || url;
    return document.readyState !== 'loading' && (some || document.readyState === 'complete') && (!css || seen(() => visible(find(css)))) && (!text || has(text)) && (!gone || !has(gone)) && (!url || location.href.includes(url));
  }

  return {
    outline,
    describe,
    aim,
    drag,
    ready,
    choose,
    scroll,
    settled,
    seek,
    at: (x, y) => {
      const el = at(x, y);
      return el && spot(el);
    },
    /** 親か、最初の子。無ければ、そのまま */
    near: (target, inward) => {
      const el = find(target);
      return spot((inward ? el.firstElementChild : el.parentElement ?? el.getRootNode().host) ?? el);
    },
    /** 要素の今の場所。もう無ければ null */
    boxes: (refs) => refs.map((one) => {
      const el = elements.get(Number(one.slice(1)))?.deref();
      return el?.isConnected ? box(el) : null;
    }),
    /** ほかのセレクターで指していた要素に、番号を付け直す（読み直した後の、メモの相手） */
    again: (css) => {
      try {
        return spot(find(css));
      } catch {
        return null;
      }
    },
    html: (target) => (target ? find(target) : document.documentElement).outerHTML,
    /** 見えている範囲と、ページの全体。x と y は、送った量。fits は、横の全体が収まる割合 */
    size() {
      const page = document.scrollingElement ?? document.documentElement;
      const { scale } = visualViewport;
      // clientWidth は、広げても変わらない（広げる前に見えていた幅のまま）
      return { x: scrollX * scale, y: scrollY * scale, width: page.clientWidth, height: page.clientHeight, wholeWidth: page.scrollWidth * scale, wholeHeight: page.scrollHeight * scale, fits: page.clientWidth / page.scrollWidth };
    },
    pressed: () => released,
    logs: () => logged,
    /** ページが読み込んだもの。status は、WebKit が教えるときだけ */
    requests: () => ['navigation', 'resource'].flatMap((type) => performance.getEntriesByType(type)).slice(-200).map(({ name, initiatorType, duration, responseStatus }) => `${responseStatus || '-'} ${initiatorType} ${Math.round(duration)}ms ${name}`),
    unsaved: () => typed,
    /** 空白や矢印を打つと、一覧や、日付や色を選ぶ macOS の画面が出るか */
    native: () => native(active()),
  };
})();
