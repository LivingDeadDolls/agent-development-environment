import { tauriConfig } from '../adapters/tauri/config.ts';
import { tauriFiles } from '../adapters/tauri/files.ts';
import { tauriHost } from '../adapters/tauri/host.ts';
import { tauriLayout } from '../adapters/tauri/layout.ts';
import { tauriPlugins } from '../adapters/tauri/plugins.ts';
import { tauriTerminals } from '../adapters/tauri/terminal.ts';
import { tauriWorkspace } from '../adapters/tauri/workspace.ts';
import type { HostPort } from '../ports/host.ts';
import type { LayoutPort } from '../ports/layout.ts';
import type { TerminalPort } from '../ports/terminal.ts';
import { Files } from './files.svelte.ts';
import { SidePanel } from './panel.svelte.ts';
import { Plugins } from './plugins.svelte.ts';
import { Settings } from './settings.svelte.ts';
import { Words } from './words.svelte.ts';
import { Workspace } from './workspace.svelte.ts';

/** ports の実装を選ぶ、ただ 1 つの場所。 */
export const host: HostPort = tauriHost;
export const layouts: LayoutPort = tauriLayout;
export const terminals: TerminalPort = tauriTerminals;
export const words = new Words(tauriHost);
export const workspace = new Workspace(tauriWorkspace);
export const settings = new Settings(tauriConfig);
export const plugins = new Plugins(tauriPlugins);
export const files = new Files(tauriFiles);
export const panel = new SidePanel(tauriLayout);
