/** 画像を PNG にする。本体と同じオリジンのもの（data: など）だけ。size は、無ければ元の大きさ。scale は、文字がぼやけないように、大きく描く倍率。 */
export async function pngOf(url: string, size?: { width: number; height: number }, scale = 1): Promise<Uint8Array> {
  const image = new Image(size?.width, size?.height);
  image.src = url;
  await image.decode();
  const { width, height } = size ?? { width: image.naturalWidth, height: image.naturalHeight };
  const canvas = new OffscreenCanvas(Math.ceil(width * scale), Math.ceil(height * scale));
  const context = canvas.getContext('2d')!;
  context.scale(scale, scale);
  context.drawImage(image, 0, 0, width, height);
  return new Uint8Array(await (await canvas.convertToBlob({ type: 'image/png' })).arrayBuffer());
}
