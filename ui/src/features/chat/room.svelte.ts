import { getContext, setContext } from 'svelte';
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

const KEY = Symbol('room');
export const provideRoom = (room: RoomState): RoomState => setContext(KEY, room);
/** 会話の画面の外（部品だけを描く試験）では undefined。 */
export const getRoom = (): RoomState | undefined => getContext<RoomState | undefined>(KEY);
