import type { HostPort } from '../ports/host.ts';

/** 捕まえていないエラーを、全部記録に残す。 */
export function logErrors(host: HostPort): void {
  const log = (error: unknown) => {
    // WebKit の stack には、エラーの文が入らない
    const text = error instanceof Error ? `${error}\n${error.stack}` : typeof error === 'string' ? error : JSON.stringify(error);
    void host.logError(text);
  };
  // error の無いものは、大きさの監視が 1 回遅れたという知らせなど、コードの誤りではない
  addEventListener('error', (event) => event.error && log(event.error));
  addEventListener('unhandledrejection', (event) => log(event.reason));
}
