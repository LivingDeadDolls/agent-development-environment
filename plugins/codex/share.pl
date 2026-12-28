# 追加したアカウントでタブを開く前に、設定だけを切り替える。ログイン・会話・利用履歴には触らない。
use strict;
use warnings;
use Fcntl 'LOCK_EX';
use File::Basename 'basename';

my $dir = shift;
my $CODEX_HOME = "$ENV{HOME}/.codex";
# 普段のフォルダ自体にはリンクを張らない。別の名前で登録されていることもあるので、実体で比べる
my ($device, $inode) = stat $dir or die "$dir: $!";
for my $path ($CODEX_HOME, $ENV{HOME}, '/') {
  my ($dev, $ino) = stat $path;
  exit if defined $dev && $dev == $device && $ino == $inode;
}

# 近い時刻に 2 つのタブを開いても、二重に退避しない
open my $lock, '>', "$ENV{TASK_PLUGIN_DATA}/share.lock" or die "$!";
flock $lock, LOCK_EX or die "$!";
my $share = ($ENV{PLUGIN_ACCOUNT_SETTINGS} // '') eq 'shared';
my $own = "$dir/.own";
my $saved = "$own/codex";
my $first = !-d $saved;
exit if !$share && $first;
for my $folder ($own, $saved) {
  next if -d $folder && !-l $folder;
  mkdir $folder, 0700 or die "$folder: $!";
}

sub there { -e $_[0] || -l $_[0] }

# MCP サーバーの設定も CODEX_HOME の設定ファイルに入っている。フォルダは中身を増減しても反映されるよう丸ごとつなぐ
my @settings = ("$CODEX_HOME/config.toml", map { "$CODEX_HOME/$_" } qw(AGENTS.md AGENTS.override.md rules skills agents prompts hooks.json plugins themes));
for my $source (@settings) {
  my $name = basename($source);
  my $local = "$dir/$name";
  my $original = "$saved/$name";
  # 最初から利用者が張っていたリンクも、元の設定として戻せるようにする
  if (!$first && -l $local && readlink($local) eq $source) {
    next if $share && -e $source;
    unlink $local or die "$local: $!";
  }
  my $move = $share ? $first || -e $source : there($original);
  if ($move && there($local)) {
    # 共通の間にリンクが別のファイルに置き換わっていても、どちらも残す
    my $to = $original;
    my $n = 0;
    $to = "$own/$name." . ++$n while there($to);
    rename $local, $to or die "$local: $!";
  }
  if ($share) {
    next unless -e $source;
    symlink $source, $local or die "$local: $!";
  } elsif (there($original)) {
    rename $original, $local or die "$original: $!";
  }
}
if (!$share) {
  rmdir $saved or die "$saved: $!";
  # 番号を付けて残したものがあれば、そのままにする
  rmdir $own;
}
