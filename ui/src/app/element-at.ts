import type { Settings } from './settings.svelte.ts';

/** 落ちた所（HostPort の onDrop と onDrag）にある要素。届く位置は、画面を拡大する前の px。 */
export function elementAt({ config }: Pick<Settings, 'config'>, x: number, y: number): Element | null {
  const zoom = config.appearance.zoom / 100;
  return document.elementFromPoint(x / zoom, y / zoom);
}
