/** アプリと更新用の JSON に入れる公開 URL。認証情報を含み得る入力は、エラーにも出さない。 */
export function releaseUrl(remote) {
  const url = URL.parse(remote.trim()
    .replace(/^git@([^:]+):/, 'https://$1/')
    .replace(/^ssh:\/\/git@([^/:]+)(?::\d+)?\//, 'https://$1/'));
  if (url?.protocol !== 'https:') return null;
  const path = url.pathname.replace(/\/$/, '').replace(/\.git$/, '');
  return path ? url.origin + path : null;
}
