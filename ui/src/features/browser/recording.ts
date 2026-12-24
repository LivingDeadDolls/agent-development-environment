/** 1 秒のコマ数。ページを撮るのに 1 コマ 30 ms ほどかかるので、これより増やすと、ページのほうが遅くなる */
const FRAMES = 12;

/** 録っている途中のもの。stop で終えて、動画（MP4）を受け取る。 */
export interface Recording {
  stop(): Promise<Blob>;
}

/** ページを録り始める。shoot は、今の見た目の画像の URL を返す口。タブの大きさが変わっても、初めの大きさのまま録る。 */
export async function record(shoot: () => Promise<string>): Promise<Recording> {
  const load = async () => {
    const image = new Image();
    image.src = await shoot();
    await image.decode();
    return image;
  };
  const first = await load();
  const canvas = document.createElement('canvas');
  // 動画にできるのは、2 で割り切れる大きさだけ
  [canvas.width, canvas.height] = [first.naturalWidth & ~1, first.naturalHeight & ~1];
  const pen = canvas.getContext('2d')!;
  pen.drawImage(first, 0, 0);
  const recorder = new MediaRecorder(canvas.captureStream(FRAMES), { mimeType: 'video/mp4', videoBitsPerSecond: 6_000_000 });
  const parts: Blob[] = [];
  recorder.ondataavailable = ({ data }) => parts.push(data);
  recorder.start(1000);
  let going = true;
  const loop = (async () => {
    while (going) {
      const next = new Promise((done) => setTimeout(done, 1000 / FRAMES));
      // 撮れない間（ほかのページに移る途中など）は、前のコマのまま
      const frame = await load().catch(() => null);
      if (frame) pen.drawImage(frame, 0, 0, canvas.width, canvas.height);
      await next;
    }
  })();
  return {
    async stop() {
      going = false;
      await loop;
      const ended = new Promise((done) => (recorder.onstop = done));
      recorder.stop();
      await ended;
      return new Blob(parts, { type: 'video/mp4' });
    },
  };
}
