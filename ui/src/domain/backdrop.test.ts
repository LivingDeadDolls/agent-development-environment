import assert from 'node:assert/strict';
import { test } from 'node:test';
import { backdrop, backdropCss, isSeeThrough } from './backdrop.ts';
import type { AppearanceConfig } from './config.ts';

const appearance = (background_image: string, background_strength: number, transparency: number) => ({ background_image, background_strength, transparency }) as AppearanceConfig;

test('画像と地の色を重ねると、設定した割合で見える', () => {
  for (const [strength, transparency] of [[30, 0], [100, 0], [0, 0], [30, 40], [100, 90], [0, 50]] as const) {
    const { image, veil } = backdrop(appearance('/a.png', strength, transparency), true);
    const seen = (1 - veil) * image;
    const near = (value: number, expected: number) => assert.ok(Math.abs(value - expected) < 1e-9, `${strength} ${transparency}: ${value} ${expected}`);
    near(1 - veil - seen, transparency / 100);
    near(seen, ((1 - transparency / 100) * strength) / 100);
  }
});

test('画像を読めなければ、地の色だけになる', () => {
  assert.deepEqual(backdrop(appearance('/none.png', 30, 0), false), { image: 0, veil: 1 });
  assert.deepEqual(backdrop(appearance('', 30, 40), false), { image: 0, veil: 0.6 });
});

test('どちらも使わなければ、標準の CSS を変えない', () => {
  assert.equal(isSeeThrough(appearance('', 30, 0)), false);
  assert.equal(backdropCss(appearance('', 30, 0), false), '');
  assert.match(backdropCss(appearance('/a.png', 25, 0), true), /^:root \{ --veil: 75%; +\}$/);
  assert.match(backdropCss(appearance('', 25, 50), false), /--veil: 50%; --ground: transparent;/);
});
