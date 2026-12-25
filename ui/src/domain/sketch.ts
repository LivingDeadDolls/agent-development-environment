/** 画像の中の場所（画素）。 */
export type Point = [x: number, y: number];

/** 画像に書き込んだもの 1 つ。pen は通った所の全部、arrow と box は初めと終わり、text は書いた所。 */
export interface Mark {
  tool: 'pen' | 'arrow' | 'box' | 'text';
  points: Point[];
  text: string;
}

const line = ([first, ...rest]: Point[]): string => `M${first!.join(' ')}${rest.map((point) => `L${point.join(' ')}`).join('')}`;

/** 書き込んだものの形（SVG の path の d）。画面と、画像に重ねるときの両方で使う。thick は、画面の 1px が画像の何画素か。 */
export function sketchPath({ tool, points }: Pick<Mark, 'tool' | 'points'>, thick: number): string {
  const [from, to] = [points[0]!, points.at(-1)!];
  if (tool === 'box') return `M${from.join(' ')}H${to[0]}V${to[1]}H${from[0]}Z`;
  if (tool !== 'arrow') return line(points);
  // 先の開きは 30 度。短い矢印でも、先が線より長くならないように
  const angle = Math.atan2(to[1] - from[1], to[0] - from[0]);
  const head = Math.min(16 * thick, Math.hypot(to[0] - from[0], to[1] - from[1]) / 2);
  const side = (turn: number): Point => [to[0] - head * Math.cos(angle + turn), to[1] - head * Math.sin(angle + turn)].map((n) => Math.round(n * 10) / 10) as Point;
  return `${line([from, to])}${line([side(Math.PI / 6), to, side(-Math.PI / 6)])}`;
}
