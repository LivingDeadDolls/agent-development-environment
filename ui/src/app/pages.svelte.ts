import { untrack } from 'svelte';
import { savedPage, type Box, type Hole, type Page, type Saving } from '../domain/page.ts';
import type { PagePort } from '../ports/pages.ts';

/** 上に出ている間、ページを押せなくするもの */
const COVERS = 'dialog[open], [popover="auto"]:popover-open';

/**
 * アプリの中のブラウザーのページ。ページは画面の下に敷いてあり、画面に開けた「穴」（何も塗らない所）から見える。
 * 画面の部品は、いつもページの上に出る。どこに穴があるかと、上に何が出ているかを、変わるたびに伝える。
 */
export class Pages {
  /** タブの名前 → ページの今。まだ動いていないものは無い */
  #now = $state.raw<Record<string, Page>>({});
  /** キーボードを受け取っているページのタブ。画面にあれば null */
  focused = $state<string | null>(null);
  /** CLI が操作しているタブと、最後に操作した場所（ページの px。キーなどなら null）。しばらくすると消える */
  acted = $state.raw<{ tab: string; at: [number, number] | null } | null>(null);
  #forget = 0;
  /** マウスを乗せているリンクの行き先 */
  hovered = $state.raw<{ tab: string; link: string } | null>(null);
  /** ダウンロード。始めた順 */
  savings = $state.raw<Saving[]>([]);
  /** 穴の場所 */
  holes = $state.raw<Box[]>([]);
  /** ダイアログやメニューが、上に出ている */
  covered = $state(false);
  readonly #open = new Map<HTMLElement, () => Omit<Hole, 'at'>>();
  /** 穴の上に出している部品（知らせ、検索の欄など） */
  readonly #over = new Set<HTMLElement>();
  /** 最後に伝えたこと。同じなら、伝えない */
  #told = '';
  #again = 0;
  #watching: { sizes: ResizeObserver; moves: MutationObserver } | null = null;
  readonly port: PagePort;

  constructor(port: PagePort) {
    this.port = port;
  }

  /** タブのページ。まだ動いていなければ、ペインの data に残してあるもの。 */
  of = (tab: string, data: unknown): Page => this.#now[tab] ?? savedPage(tab, data);

  /** ページで起きたことを受け取り始める。返した口でやめる。 */
  start(): () => void {
    const stop = this.port.onNews((news) => {
      if (news.kind === 'focus') this.focused = news.tab;
      else if (news.kind === 'gone') {
        const { [news.tab]: _, ...rest } = this.#now;
        this.#now = rest;
      }
      else if (news.kind === 'hover') this.hovered = news.link === null ? null : { tab: news.tab, link: news.link };
      else if (news.kind === 'saving') {
        const { kind: _, ...saving } = news;
        const known = this.savings.some(({ id }) => id === saving.id);
        this.savings = known ? this.savings.map((one) => (one.id === saving.id ? saving : one)) : [...this.savings, saving];
      }
      else if (news.kind === 'acted') {
        const at = news.at ?? (this.acted?.tab === news.tab ? this.acted.at : null);
        this.acted = { tab: news.tab, at };
        clearTimeout(this.#forget);
        this.#forget = window.setTimeout(() => (this.acted = null), 2500);
      }
      else this.#now = { ...this.#now, [news.tab]: news };
    });
    // 画面だけが読み込み直されたときは、ページは動き続けている。失敗しても、次に変わったときに届く
    void this.port.list().then(
      (pages) => (this.#now = { ...Object.fromEntries(pages.map((page) => [page.tab, page])), ...this.#now }),
      () => {},
    );
    void this.port.downloads().then(
      (all) => (this.savings = [...all.filter(({ id }) => !this.savings.some((one) => one.id === id)), ...this.savings]),
      () => {},
    );
    return stop;
  }

  /** ほかの、開いているページ。どこにも残さないものは、ほかのタブには見せない。 */
  opened = (tab: string): Page[] => Object.values(this.#now).filter((page) => page.tab !== tab && !page.private);

  async forgetSaving(id: number): Promise<void> {
    await this.port.download('forget', id);
    this.savings = this.savings.filter((one) => one.id !== id);
  }

  /** el の所に穴を開け、ページを見せる。hole は、見せるページ。返した口でふさぐ。 */
  open(el: HTMLElement, hole: () => Omit<Hole, 'at'>): () => void {
    this.#open.set(el, hole);
    const { sizes, moves } = this.#watch();
    sizes.observe(el);
    // ペインは、大きさを変えずに動くことも、隠れることもある
    const pane = el.closest('[data-pane]');
    if (pane) moves.observe(pane, { attributes: true, attributeFilter: ['style', 'class'] });
    // 付ける側の $effect に、ページの今を見張らせない。変わるたびに、ふさいで開け直すことになる
    untrack(this.#measure);
    return () => {
      this.#open.delete(el);
      sizes.unobserve(el);
      untrack(this.#measure);
    };
  }

  /** 穴の上に出している部品。そこを押しても、ページには渡さない。`{@attach pages.over}` として付ける。 */
  over = (el: HTMLElement): (() => void) => {
    this.#over.add(el);
    const { sizes } = this.#watch();
    sizes.observe(el);
    untrack(this.#measure);
    return () => {
      this.#over.delete(el);
      sizes.unobserve(el);
      untrack(this.#measure);
    };
  };

  #watch() {
    if (this.#watching) return this.#watching;
    addEventListener('resize', this.#measure);
    // メニューの開け閉め。伝わらない出来事なので、capture で受ける
    addEventListener('toggle', this.#measure, true);
    const moves = new MutationObserver(this.#measure);
    // ダイアログの開け閉め
    moves.observe(document, { subtree: true, attributes: true, attributeFilter: ['open'] });
    this.#watching = { sizes: new ResizeObserver(this.#measure), moves };
    return this.#watching;
  }

  /** 穴の場所と、上に出ているものを調べ、変わっていれば伝える。 */
  #measure = (): void => {
    const box = (el: HTMLElement): Box => {
      const { x, y, width, height } = el.getBoundingClientRect();
      return { x, y, width, height };
    };
    const seen = ({ width, height }: Box) => width > 0 && height > 0;
    // 隠れたタブの中身も、作り直さずに残っている
    const visible = (el: HTMLElement) => el.checkVisibility({ visibilityProperty: true });
    const open = [...this.#open].filter(([el]) => visible(el));
    const holes = open.map(([el, hole]) => ({ ...hole(), at: box(el) })).filter(({ at }) => seen(at));
    // ブラウザーを使っていなければ、何もしない
    if (!holes.length && !this.holes.length) return;
    const over = [...this.#over].filter(visible).map(box).filter(seen);
    const covered = !!document.querySelector(COVERS);
    // 閉じずに消えたダイアログは、出来事が届かないので、出ている間は見続ける
    clearTimeout(this.#again);
    if (covered) this.#again = window.setTimeout(this.#measure, 300);
    const now = JSON.stringify([holes, over, covered]);
    if (now === this.#told) return;
    this.#told = now;
    this.holes = holes.map(({ at }) => at);
    this.covered = covered;
    this.port.place(holes, over, covered);
  };
}
