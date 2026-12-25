import { AnnotationEditorType, AnnotationMode, getDocument, PasswordResponses, PDFWorker, type PDFDocumentLoadingTask } from 'pdfjs-dist/legacy/build/pdf.mjs';
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';
import { EventBus, PDFFindController, PDFLinkService, PDFViewer } from 'pdfjs-dist/legacy/web/pdf_viewer.mjs';

/** 要るときだけ読むもの（日本語の文字の表と、画像の読み方）の置き場所。アプリには、vite.config.ts が入れる */
const PARTS = new URL(import.meta.env.DEV ? '/node_modules/pdfjs-dist/' : '/pdf/', document.baseURI).href;
/** 部品が付ける文言（英語）は使わない。読み上げの名前は、こちらで付ける（onPage） */
const silent = {
  getLanguage: () => 'en-us',
  getDirection: () => 'ltr',
  get: async () => '',
  translate: async () => {},
  translateOnce: async () => {},
  destroy: async () => {},
  pause() {},
  resume() {},
} as unknown as ConstructorParameters<typeof PDFViewer>[0]['l10n'];

export interface PdfEvents {
  /** 見ているページと、全部の数 */
  onPage(page: number, count: number): void;
  /** ページの名前（読み上げ） */
  nameOf(page: number): string;
  /** 倍率。fit なら、幅に合わせている */
  onScale(scale: number, fit: boolean): void;
  /** 見ている所。load に渡すと、そこに戻る */
  onPlace(place: string): void;
  /** 見つかった数と、今いる所（1 から。無ければ 0） */
  onFound(count: number, index: number): void;
  /** パスワードを聞く。wrong は、前のものが違ったとき。やめたら null */
  askPassword(wrong: boolean): Promise<string | null>;
}

export interface Pdf {
  /** place は、前に見ていた所。無ければ、初めのページを幅に合わせる。パスワードを聞くのをやめたら false */
  load(data: ArrayBuffer, password: string | undefined, place: string | undefined): Promise<boolean>;
  /** 幅に合わせる（'fit'）か、大きくする・小さくする */
  zoom(how: 'fit' | 'in' | 'out'): void;
  /** 倍率を factor 倍にする。x と y（画面の中の px）にあるものは動かさない */
  scale(factor: number, x: number, y: number): void;
  /** 探す。again なら、次（back なら前）へ。text が空なら、印を消す */
  find(text: string, again?: boolean, back?: boolean): void;
  close(): void;
}

/** container の中に、PDF を見せる。container は position: absolute で、中に .pdfViewer を 1 つ置いておく（部品の決まり）。 */
export function openPdf(container: HTMLDivElement, { onPage, nameOf, onScale, onPlace, onFound, askPassword }: PdfEvents): Pdf {
  const eventBus = new EventBus();
  const linkService = new PDFLinkService({ eventBus });
  const findController = new PDFFindController({ eventBus, linkService });
  // 入力欄は、書き込めないので、絵として出す
  const viewer = new PDFViewer({ container, eventBus, linkService, findController, l10n: silent, annotationMode: AnnotationMode.ENABLE, annotationEditorMode: AnnotationEditorType.DISABLE, enableSelectionRendering: false });
  linkService.setViewer(viewer);
  // 部品に任せると、tauri:// では別のオリジンとみなされて、画面を描くスレッドで動く
  const port = new Worker(workerUrl, { type: 'module' });
  const worker = PDFWorker.create({ port });
  let task: PDFDocumentLoadingTask | null = null;
  let place: string | undefined;

  const page = () => onPage(viewer.currentPageNumber, viewer.pagesCount);
  const found = ({ matchesCount: { total, current } }: { matchesCount: { total: number; current: number } }) => onFound(total, current);
  eventBus.on('pagesinit', () => {
    viewer.currentScaleValue = 'page-width';
    if (place) linkService.setHash(place);
    page();
  });
  eventBus.on('pagechanging', page);
  eventBus.on('pagerendered', ({ source, pageNumber }: { source: { div: HTMLElement }; pageNumber: number }) => (source.div.ariaLabel = nameOf(pageNumber)));
  eventBus.on('scalechanging', ({ scale, presetValue }: { scale: number; presetValue?: string }) => onScale(scale, presetValue === 'page-width'));
  eventBus.on('updateviewarea', ({ location }: { location: { pdfOpenParams: string } }) => onPlace(location.pdfOpenParams.slice(1)));
  eventBus.on('updatefindmatchescount', found);
  eventBus.on('updatefindcontrolstate', found);
  // 欄や分割の幅が変わったら、合わせ直す。隠れていて幅が無いときは、倍率が負になる
  const sized = new ResizeObserver(() => {
    if (!viewer.pagesCount || container.clientWidth < 80) return;
    if (viewer.currentScaleValue === 'page-width') viewer.currentScaleValue = 'page-width';
    viewer.update();
  });
  sized.observe(container);

  return {
    async load(data, password, before) {
      const [old, own] = [task, getDocument({ data, password, worker, cMapUrl: `${PARTS}cmaps/`, wasmUrl: `${PARTS}wasm/`, useWorkerFetch: true, enableXfa: false })];
      task = own;
      let refused = false;
      own.onPassword = async (answer: (password: string) => void, reason: number) => {
        const typed = await askPassword(reason === PasswordResponses.INCORRECT_PASSWORD);
        refused = typed === null;
        if (typed === null) await own.destroy();
        else answer(typed);
      };
      try {
        const document = await own.promise;
        // 待つ間に、次のものを読み始めた
        if (task !== own) return true;
        place = before;
        viewer.setDocument(document);
        linkService.setDocument(document, null);
        await old?.destroy();
        return true;
      } catch (e) {
        if (refused) return false;
        throw e;
      }
    },
    zoom(how) {
      if (how === 'fit') viewer.currentScaleValue = 'page-width';
      else if (how === 'in') viewer.increaseScale();
      else viewer.decreaseScale();
    },
    // 続けて変えている間は、今の絵を伸ばすだけにして、止まってから描き直す
    scale: (scaleFactor, x, y) => viewer.updateScale({ drawingDelay: 300, scaleFactor, origin: [x, y] }),
    find(text, again = false, back = false) {
      if (!text) return eventBus.dispatch('findbarclose', { source: container });
      eventBus.dispatch('find', { source: container, type: again ? 'again' : '', query: text, caseSensitive: false, entireWord: false, highlightAll: true, findPrevious: back, matchDiacritics: false });
    },
    close() {
      sized.disconnect();
      // 描きかけと、文字を選ぶための受け口（document に付いている）を外す
      viewer.setDocument(null as never);
      void task?.destroy().finally(() => (worker.destroy(), port.terminate()));
    },
  };
}
