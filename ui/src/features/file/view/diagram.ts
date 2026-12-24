import mermaid from 'mermaid';

let count = 0;

/** 作った図。width と height は、実際の大きさ（px） */
export interface Drawn {
  /** 画像の URL。<img> で見せるので、中に何が書いてあっても動かない */
  url: string;
  width: number;
  height: number;
}

/** Mermaid の図を描く。書き間違いは、どの行かの付いた Error を投げる。大きいので、使うときに読み込む（DiagramText.svelte）。 */
export async function draw(text: string, dark: boolean): Promise<Drawn> {
  mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: dark ? 'dark' : 'default' });
  const { svg, width, height } = await mermaid.render(`diagram-${++count}`, text);
  return { url: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`, width, height };
}

/** 図を PNG にする。文字がぼやけないように、2 倍の大きさで描く。 */
export async function toPng({ url, width, height }: Drawn): Promise<Uint8Array> {
  const image = new Image(width, height);
  image.src = url;
  await image.decode();
  const canvas = new OffscreenCanvas(Math.ceil(width * 2), Math.ceil(height * 2));
  const context = canvas.getContext('2d')!;
  context.scale(2, 2);
  context.drawImage(image, 0, 0, width, height);
  return new Uint8Array(await (await canvas.convertToBlob({ type: 'image/png' })).arrayBuffer());
}
