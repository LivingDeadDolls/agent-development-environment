import { tauriHost } from '../adapters/tauri/host.ts';
import type { HostPort } from '../ports/host.ts';

/** ports の実装を選ぶ、ただ 1 つの場所。 */
export const host: HostPort = tauriHost;
