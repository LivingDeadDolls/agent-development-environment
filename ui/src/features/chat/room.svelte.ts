import { getContext, setContext } from 'svelte';
import type { Nearby } from '../../components/nearby.ts';
import type { Shown } from '../../components/PictureDialog.svelte';

/** 1 つの会話の画面（Room.svelte）の中で、どの部品も使うもの。 */
export class RoomState {
  readonly task: number;
  /** 大きく見せている画像。行は、続きが届くと作り直されるので、行の外で見せる（RoomOverlay.svelte） */
  pictures = $state.raw<{ all: Shown[]; at: number } | null>(null);

  constructor(task: number) {
    this.task = task;
  }
}

/** やり取りの並び（Timeline.svelte）の中で使うもの。近くまで送られたかを知らせる口は、並びを描いた後に入る。 */
export class Nearness {
  nearby = $state.raw<Nearby>();
}

const NEAR = Symbol('nearness');
export const provideNearness = (near: Nearness): Nearness => setContext(NEAR, near);
/** el が近くにある間、true を返す口。並びの外（許可の確認など）では、いつも近くにあるとみなす。部品を作るときに呼ぶ。 */
export function nearness(el: () => Element | undefined): () => boolean {
  const near = getContext<Nearness | undefined>(NEAR);
  let is = $state(!near);
  $effect(() => {
    const [own, nearby] = [el(), near?.nearby];
    if (own && nearby) return nearby(own, (now) => (is = now));
  });
  return () => is;
}

const KEY = Symbol('room');
export const provideRoom = (room: RoomState): RoomState => setContext(KEY, room);
/** 会話の画面の外（部品だけを描く試験）では undefined。 */
export const getRoom = (): RoomState | undefined => getContext<RoomState | undefined>(KEY);
