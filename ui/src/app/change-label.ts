import type { Area, ChangedFile } from '../domain/changes.ts';
import type { Translate } from '../domain/translate.ts';
import type { Scope } from '../domain/patch.ts';

/** 変更の置き場所の名前。 */
export const areaLabel = (t: Translate, area: Area): string =>
  ({ conflicted: t('change-area-conflicted'), staged: t('change-area-staged'), unstaged: t('change-area-unstaged'), untracked: t('change-area-untracked'), committed: t('change-area-committed') })[area];

/** ファイルがどう変わったか。 */
export function kindLabel(t: Translate, { area, kind, old }: ChangedFile): string {
  if (area === 'conflicted') return t('change-area-conflicted');
  if (area === 'untracked') return t('change-area-untracked');
  const labels = { added: t('change-kind-added'), changed: t('change-kind-changed'), deleted: t('change-kind-deleted'), renamed: t('change-kind-renamed', { old: old ?? '' }), copied: t('change-kind-copied', { old: old ?? '' }), retyped: t('change-kind-retyped') };
  return labels[kind];
}

/** ぶつかった両側の選び方。リベースでは、git の言う ours が取り込み先で、theirs が自分のコミット */
export const takeLabels = (t: Translate, rebasing: boolean): { ours: string; theirs: string } =>
  rebasing ? { ours: t('change-take-onto'), theirs: t('change-take-own') } : { ours: t('change-take-current'), theirs: t('change-take-incoming') };

/** 何と何を比べているか。base は、起点のブランチの名前 */
export function scopeLabel(t: Translate, scope: Scope, base: string | null): string {
  if (scope.kind === 'branch') {
    const name = scope.base ?? base;
    return name ? t('diff-scope-branch', { branch: name }) : t('diff-scope-base');
  }
  if (scope.kind === 'commit') return t('diff-scope-commit', { commit: scope.id.slice(0, 7) });
  if (scope.kind === 'trees') return t('diff-scope-trees');
  return { uncommitted: t('diff-scope-uncommitted'), committed: t('diff-scope-committed'), staged: t('diff-scope-staged'), unstaged: t('diff-scope-unstaged') }[scope.kind];
}
