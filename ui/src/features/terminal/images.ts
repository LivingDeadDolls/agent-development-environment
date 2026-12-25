import { ImageAddon } from '@xterm/addon-image';
import type { ITerminalAddon, Terminal } from '@xterm/xterm';

/**
 * 画像の上限。中のプログラムが何枚でも送れるので、メモリを使い切らせない。
 * 1 枚は 4096 × 4096 まで、送られてくるのは 16 MB まで、1 つの画面が持つのは 64 MB まで（越えたら、古いものから捨てる）
 */
const LIMITS = { pixelLimit: 4096 * 4096, storageLimit: 64, sixelSizeLimit: 16e6, iipSizeLimit: 16e6, kittySizeLimit: 16e6 };
/** kitty の形で、PNG のまま送られたもの（f=100） */
const PNG = 100;

interface Sent {
  data: Blob;
  format: number;
  compression?: string;
}
/** 部品の、kitty の形を受けるところ。 */
interface Kitty {
  _createBitmap(image: Sent): Promise<ImageBitmap>;
  _decompress(data: Uint8Array<ArrayBuffer>, format: CompressionFormat): Promise<Uint8Array>;
  _decompressZlib(data: Uint8Array): Promise<Uint8Array<ArrayBuffer>>;
}

/** 部品は、縮めて送られたものを全部広げてから大きさを確かめるので、数百 KB の出力で、数百 MB のメモリを取れる。広げながら確かめる。 */
function guard(kitty: Kitty) {
  kitty._decompress = async (data, format) => {
    const reader = new Blob([data]).stream().pipeThrough(new DecompressionStream(format)).getReader();
    const parts: Uint8Array<ArrayBuffer>[] = [];
    let size = 0;
    for (let next = await reader.read(); !next.done; next = await reader.read()) {
      size += next.value.length;
      if (size > LIMITS.pixelLimit * 4) {
        void reader.cancel();
        throw new Error('the image is too large');
      }
      parts.push(next.value);
    }
    return new Uint8Array(await new Blob(parts).arrayBuffer());
  };
  const create = kitty._createBitmap;
  kitty._createBitmap = async (image) => {
    const data = image.compression ? new Blob([await kitty._decompressZlib(new Uint8Array(await image.data.arrayBuffer()))]) : image.data;
    if (image.format === PNG) {
      // 幅と高さは、決まった所にある
      const head = new DataView(await data.slice(0, 24).arrayBuffer());
      if (head.byteLength < 24 || head.getUint32(16) * head.getUint32(20) > LIMITS.pixelLimit) throw new Error('the image is too large');
    }
    return create.call(kitty, { ...image, data, compression: undefined });
  };
}

/** 画像（kitty・Sixel・iTerm2 の形）を出す。返したものを片付けると、もう出さない。 */
export function installImages(term: Terminal): ITerminalAddon {
  const addon = new ImageAddon(LIMITS);
  term.loadAddon(addon);
  guard((addon as unknown as { _handlers: Map<string, Kitty> })._handlers.get('kitty')!);
  return addon;
}
