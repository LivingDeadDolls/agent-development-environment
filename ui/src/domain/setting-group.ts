import type { PluginSetting, SettingGroup } from './plugin.ts';

/** 選んでいるセットの番号。どのセットとも違えば custom、プロジェクトの側で何も決めていなければ null（全体の設定と同じ） */
export type Chosen = number | 'custom' | null;

/** settings は、プラグインの設定。project は、プロジェクトの側の値を見るとき。 */
export function chosenSet({ keys, sets }: Pick<SettingGroup, 'keys' | 'sets'>, settings: Pick<PluginSetting, 'key' | 'value' | 'own'>[], project: boolean): Chosen {
  const parts = settings.filter(({ key }) => keys.includes(key));
  if (project && parts.every(({ own }) => own === null)) return null;
  const now = sets.findIndex(({ values }) => parts.every(({ key, value, own }) => values[key] === (project ? (own ?? value) : value)));
  return now < 0 ? 'custom' : now;
}
