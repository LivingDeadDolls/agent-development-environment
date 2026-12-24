import type { AppearanceConfig } from './config.ts';

/** 背景の画像か、窓の後ろが透けて見える。 */
export const isSeeThrough = ({ background_image, transparency }: AppearanceConfig): boolean => background_image !== '' || transparency > 0;

/** 画像と、窓の地の色の濃さ（0〜1）。地の色を画像の上に重ねて、合わせた濃さが、設定した割合になるようにする。hasImage は、画像を読めたか。 */
export function backdrop({ background_strength, transparency }: AppearanceConfig, hasImage: boolean): { image: number; veil: number } {
  const solid = 1 - transparency / 100;
  const image = hasImage ? (solid * background_strength) / 100 : 0;
  const veil = solid - image;
  return { image: image && image / (1 - veil), veil };
}

/** 地の色の濃さの CSS。変数は app.css。 */
export const backdropCss = (appearance: AppearanceConfig, hasImage: boolean): string =>
  isSeeThrough(appearance) ? `:root { --veil: ${backdrop(appearance, hasImage).veil * 100}%; ${appearance.transparency ? '--ground: transparent;' : ''} }` : '';
