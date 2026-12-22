import type { MessageLayer } from '../domain/translate.ts';

/** アプリそのものとやりとりする口。 */
export interface HostPort {
  /** 引く順に並んだ文言の表（1 つ以上） */
  messageLayers(): Promise<MessageLayer[]>;
  /** 予期しないエラーを、調べるための記録に残す。失敗しても reject しない */
  logError(message: string): Promise<void>;
}
