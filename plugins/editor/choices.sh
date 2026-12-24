#!/bin/sh
# この Mac にあるエディターを、「値<タブ>名前」で並べる
set -eu
osascript -l JavaScript "$(dirname "$0")/apps.js"
# スクリプトの PATH には、利用者が .zshrc などで足した場所が無い。よく使われる所だけを見る
PATH="$HOME/.local/bin:$HOME/.local/share/mise/shims:$HOME/.nix-profile/bin:/opt/local/bin:$PATH"
for one in "vim Vim" "nvim Neovim"; do
  command -v "${one% *}" > /dev/null || continue
  printf '%s\t%s\n' "${one% *}" "${one#* }"
done
