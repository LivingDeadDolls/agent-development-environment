import type { MessageLayer } from '../domain/translate.ts';

/** 起動のときに要るものを core から受け取る口。 */
export interface HostPort {
  /** 引く順に並んだ文言の表（1 つ以上） */
  messageLayers(): Promise<MessageLayer[]>;
}
