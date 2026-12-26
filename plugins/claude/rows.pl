# accounts の行をまとめて読み、調べ直す設定ディレクトリ（stale）、メニューの選択肢（choices）か、設定の行（page）を出す。
# アカウントごとに cksum・find・cat などを何度も起動すると、保存してあっても一覧を開くのに何秒もかかる。
use strict;
use warnings;
use File::Basename qw(basename);

my ($mode, $who_minutes, $used_minutes, $usual, $out, $spent, $current) = @ARGV;

# saved_at と同じ POSIX cksum。パスのバイト列の後ろに、長さを下位のバイトから足す。
sub cksum {
  my ($path) = @_;
  my @bytes = unpack 'C*', $path;
  for (my $n = length $path; $n; $n >>= 8) { push @bytes, $n & 255 }
  my $crc = 0;
  for my $byte (@bytes) {
    $crc ^= $byte << 24;
    for (1 .. 8) {
      $crc = (($crc << 1) ^ ($crc & 0x80000000 ? 0x04c11db7 : 0)) & 0xffffffff;
    }
  }
  return $crc ^ 0xffffffff;
}

# macOS の find -mmin -N と同じく、リンクならリンクの更新時刻を見る。
sub fresh {
  my ($file, $minutes) = @_;
  my $mtime = (lstat $file)[9];
  return defined $mtime && time - $mtime <= $minutes * 60;
}

# 空のファイル（調べても分からなかった）は、無い・古い（undef）とは別。
sub saved {
  my ($file, $minutes) = @_;
  return undef unless fresh($file, $minutes);
  open my $fh, '<', $file or return undef;
  my $line = <$fh> // '';
  chomp $line;
  return $line;
}

# 枠ごとに「見出し=割合=文=色」。メニューは、特定のモデルだけの枠を除いて、いちばん上限に近いものだけ。
sub meters {
  my ($used) = @_;
  my (@bars, $most);
  for my $limit (split /\t/, $used) {
    my ($minutes, $percent, $tone, $name) = split /:/, $limit, -1;
    if ($mode eq 'choices') {
      next if length $name || !length $percent || (defined $most && $percent <= $most);
      $most = $percent;
      @bars = ();
    }
    my $span = length $name ? $name : $minutes % 1440 == 0 ? $minutes / 1440 . 'd' : sprintf('%gh', $minutes / 60);
    push @bars, "$span=$percent=$percent% $spent=$tone";
  }
  return join "\t", @bars;
}

while (<STDIN>) {
  chomp;
  my ($folder, $name) = split /\t/, $_, 2;
  (my $dir = $folder) =~ s{^~/}{$ENV{HOME}/};
  my $key = cksum($dir);
  my $who = saved("$ENV{TASK_PLUGIN_DATA}/who-$key", $who_minutes);
  my ($email, $org, $plan, $status) = split /\t/, $who // '';
  my $signed_out = ($status // '') eq 'out';
  my $show_usage = !$signed_out && $ENV{PLUGIN_USAGE} ne 'false';
  my $usage_file = "$ENV{TASK_PLUGIN_DATA}/used-$key";
  if ($mode eq 'stale') {
    print "$folder\n" if !defined $who || ($show_usage && !fresh($usage_file, $used_minutes));
    next;
  }

  my $used = $show_usage ? saved($usage_file, $used_minutes) : '';
  my $title = $email;
  if (!length $title) {
    $title = length $name ? $name : length $folder ? basename($folder) : $usual;
    $name = '';
  }
  my @row = ($folder, $title, $name);
  if ($mode eq 'page') {
    my $detail = $signed_out ? $out : join ' · ', grep { length } $org, $plan;
    my $active = $dir eq $current;
    my @actions = ('rename');
    unshift @actions, 'use' unless $active;
    push @actions, 'remove' if length $dir;
    push @row, $detail, ($active ? 'current' : ''), join(' ', @actions);
  }
  print join("\t", @row, meters($used // '')), "\n";
}
