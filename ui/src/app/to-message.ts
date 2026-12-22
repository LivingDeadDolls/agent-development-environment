import { message, type Message } from '../domain/translate.ts';

/** catch したものを、画面に出す文にする。core のエラーは Message で届く。 */
export function toMessage(error: unknown): Message {
  if (typeof error === 'object' && error !== null && 'key' in error) return error as Message;
  console.error(error);
  return message('error-unexpected');
}
