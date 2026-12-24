// 画像を、正しい向きで、決まった大きさに収めて、新しい画像に描き直す（sips -j で動かす。使えるものは man sips）。
// 写し取るのは画素だけなので、写した場所やカメラの名前などは残らない。
const image = sips.images[0];
const { width, height } = image.size;
if (!(width > 0 && height > 0)) throw new Error('unreadable');
const { Orientation } = image.properties;
const turn = Orientation > 1 && Orientation <= 8 ? Orientation : 1;

// paper なら、透けている所を白くする（JPEG は透けない）
function draw(longest, paper) {
  const ratio = Math.min(1, longest / Math.max(width, height));
  const w = Math.max(1, Math.round(width * ratio));
  const h = Math.max(1, Math.round(height * ratio));
  const canvas = turn > 4 ? new Canvas(h, w) : new Canvas(w, h);
  const context = canvas.getContext('2d');
  if (paper) {
    context.fillStyle = 'white';
    context.fillRect(0, 0, canvas.width, canvas.height);
  }
  // EXIF の向き（1 から 8）を、正しい向きに直す行列
  const turns = [
    [1, 0, 0, 1, 0, 0],
    [-1, 0, 0, 1, w, 0],
    [-1, 0, 0, -1, w, h],
    [1, 0, 0, -1, 0, h],
    [0, 1, 1, 0, 0, 0],
    [0, 1, -1, 0, h, 0],
    [0, -1, -1, 0, h, w],
    [0, -1, 1, 0, 0, w],
  ];
  context.transform(...turns[turn - 1]);
  context.drawImage(image, 0, 0, w, h);
  return canvas;
}

// エージェントは、これより大きい画像を、自分で縮めるか断る
const LONGEST = 2000;
new Output(draw(LONGEST, false), 'image.png').addToQueue();
new Output(draw(LONGEST, true), 'image.jpg').addToQueue();
new Output(draw(512, true), 'small.jpg').addToQueue();
