#!/usr/bin/perl
# 設定の子ページ「アカウント」と、設定「アカウント」の選択肢。アカウントは、gh の設定フォルダ（GH_CONFIG_DIR）で分ける。
# 引数が無ければ、1 アカウント 1 行で出す。config_dir なら選択肢を出す。あとは、その操作をする:
# add（ログインして追加）・cancel（追加を待つのをやめる）・use（切り替え）・rename（名前を変更）・remove（登録を外す）・move（並べ替え）。
# 2 つ目の引数は、行の値（フォルダ。空なら、普段のログイン）、3 つ目は、打った名前か、動かした後の順番
use strict;
use warnings;
use utf8;
use Digest::MD5 'md5_hex';
use Encode qw(decode_utf8 encode_utf8);
use Fcntl ':flock';
use File::Basename 'basename';
use File::Path 'remove_tree';
use File::Temp ();
use FindBin '$Bin';
use IO::Select;
use POSIX ();
require "$Bin/common.pl";
our ($DATA, $JSON, %QUIET);

# 追加を待っている間に、やめると伝えるためのファイル
my $STOP = "$DATA/stop-login";
# 一覧に出す [フォルダ, 名前] と、フォルダとして読めなかった項目（書き戻すときに消さない）
my (@rows, @unread);

# 設定には「仕事=~/.config/gh-work, ~/gh-home, 自宅=」のように、並べる順に書いてある。最後のものは普段のログインで、
# 名前が無ければ「=」だけ。書いてなければ、先頭にする。使っているもの（$current）が無ければ（前の版の「gh の設定フォルダ」に
# 書いたものなど）、最後に足す。相対パスは出さない（動かしたフォルダごとに、別の場所になる）
sub read_accounts {
  my ($written, $current) = @_;
  my %seen;
  @rows = @unread = ();
  for my $item (grep { $_ ne '' } map { s/^\s+|\s+$//gr } split /[,\n]/, $written) {
    my ($name, $folder) = $item !~ m{^~?/} && $item =~ /^(.*?)\s*=\s*(.*)$/ ? ($1, $2) : ('', $item);
    if ($folder ne '' && $folder !~ m{^~?/.}) {
      push @unread, $item;
    } else {
      push @rows, [$folder, $name] unless $seen{ expand($folder) }++;
    }
  }
  unshift @rows, ['', ''] unless $seen{''};
  push @rows, [$current, ''] if $current =~ m{^~?/[^,]+$} && !$seen{ expand($current) };
}

sub set_to { my ($key, $value) = @_; app('config', 'set', "plugins.github.$key", '--', $value) }

# 今の設定を読み直し、変えて、書き戻す。続けて頼まれたとき、前の変更を消さないように、1 つずつ動かす。
# $change には、使っているアカウントを渡す。偽を返したら、書き戻さない
sub change {
  my ($change) = @_;
  open my $lock, '>', "$DATA/accounts.lock" or die "$DATA/accounts.lock: $!\n";
  flock $lock, LOCK_EX or die "flock: $!\n";
  my %now = map { my ($key, $value) = split /\t/; ($key => $value // '') } split /\n/, app('config', 'list');
  my $current = $now{'plugins.github.config_dir'} // '';
  read_accounts($now{'plugins.github.accounts'} // '', $current);
  $change->($current) or return;
  # 名前の無い普段のログインは、先頭なら書かなくてよい
  my @items = map { my ($folder, $name) = @{ $rows[$_] }; $name ne '' || ($folder eq '' && $_) ? "$name=$folder" : $folder } 0 .. $#rows;
  set_to(accounts => join ', ', grep { $_ ne '' } @items, @unread);
}

sub saved_at { return "$DATA/who-" . md5_hex(encode_utf8(expand($_[0]))) }
sub who { return eval { $JSON->decode(slurp(saved_at($_[0]))) } // {} }

# 誰でログインしているかを、gh に聞く。{ login, host, state }。state は、ログインしていなければ out、期限切れなら expired
sub ask_who {
  my ($gh, $folder) = @_;
  my $dir = expand($folder);
  return { state => 'out' } if $dir ne '' && !-d $dir;
  my (undef, $out) = run([$gh, 'auth', 'status', '--json', 'hosts'], env => $dir eq '' ? {} : { GH_CONFIG_DIR => $dir }, limit => 15);
  my $hosts = $JSON->decode($out)->{hosts};
  my %on = map { my ($one) = grep { $$_{active} } @{ $$hosts{$_} }; $one ? ($_ => $one) : () } keys %$hosts;
  my ($host) = grep { $on{$_} } 'github.com', sort keys %on;
  return { state => 'out' } unless defined $host;
  my $one = $on{$host};
  return { login => $$one{login} || who($folder)->{login}, host => $host, state => ($$one{error} // '') =~ /\b401\b/ ? 'expired' : '' };
}

# 古くなったものだけを、まとめて聞き直す。聞けなければ、前の結果のまま
sub refresh {
  my @stale = grep { !fresh(saved_at($$_[0]), 120) } @rows or return;
  my $gh = eval { gh_path() } or return;
  my @asking;
  for my $row (@stale) {
    my $pid = fork // die "fork: $!\n";
    if (!$pid) {
      eval { put(saved_at($$row[0]), $JSON->encode(ask_who($gh, $$row[0]))) };
      POSIX::_exit(0);
    }
    push @asking, $pid;
  }
  waitpid $_, 0 for @asking;
}

sub show {
  my ($page) = @_;
  my $current = env('PLUGIN_CONFIG_DIR');
  read_accounts(env('PLUGIN_ACCOUNTS'), $current);
  refresh();
  for (@rows) {
    my ($folder, $name) = @$_;
    my $who = who($folder);
    my $title = $$who{login} // '';
    # 誰か分からなければ、付けた名前か、フォルダの名前
    ($title, $name) = ($name ne '' ? $name : $folder ne '' ? basename($folder) : t('account-usual'), '') if $title eq '';
    my @row = ($folder, $title, $name);
    if ($page) {
      my $active = expand($folder) eq expand($current);
      my $detail = $$who{state} ? { out => t('account-out'), expired => t('account-expired') }->{ $$who{state} } : ($$who{host} // 'github.com') ne 'github.com' ? $$who{host} : '';
      push @row, $detail, $active ? 'current' : '', join ' ', $active ? () : 'use', 'rename', $folder eq '' ? () : 'remove';
    }
    print encode_utf8(join("\t", @row)), "\n";
  }
}

# ブラウザーでログインし、終わるまで待つ。やめたら 0。gh が出す 1 回限りのコードを、コピーしてからブラウザーを開く
sub login {
  my ($gh, $dir) = @_;
  my $pid = open(my $said, '-|') // die "fork: $!\n";
  if (!$pid) {
    open STDIN, '<', '/dev/null';
    open STDERR, '>&', \*STDOUT;
    # 環境変数のトークンがあると、gh はログインを断る
    delete @ENV{qw(GH_TOKEN GITHUB_TOKEN)};
    %ENV = (%ENV, %QUIET, GH_CONFIG_DIR => encode_utf8($dir));
    { no warnings 'exec'; exec { encode_utf8($gh) } encode_utf8($gh), qw(auth login --hostname github.com --git-protocol https --web) }
    POSIX::_exit(127);
  }
  my ($ready, $text, $opened, $ended) = (IO::Select->new($said), '');
  # コードの期限は 15 分
  my $until = time + 900;
  while (!$ended && time < $until && !-e $STOP) {
    next unless $ready->can_read(0.25);
    $ended = !sysread $said, $text, 4096, length $text;
    if (!$opened && $text =~ /\b([A-Z0-9]{4}-[A-Z0-9]{4})\b/) {
      my $code = $1;
      my ($url) = $text =~ m{(https://\S+)} or next;
      run(['pbcopy'], input => $code);
      run(['open', $url]);
      $opened = 1;
    }
  }
  kill 'TERM', $pid unless $ended;
  close $said;
  return 0 if -e $STOP;
  problem('login', detail => decode_utf8($text) =~ s/\s+\z//r) if $? || !$ended;
  return 1;
}

my %DOING = (
  '' => sub { show(1) },
  config_dir => sub { show(0) },
  add => sub {
    unlink $STOP;
    my $gh = gh_path();
    mkdir "$DATA/accounts";
    my $dir = decode_utf8(File::Temp::tempdir('XXXXXX', DIR => encode_utf8("$DATA/accounts")));
    my $kept = eval {
      login($gh, $dir) && do {
        my $home = env('HOME');
        change(sub { push @rows, [$dir =~ s{^\Q$home\E/}{~/}r, ''] });
        1;
      };
    };
    my $problem = $@;
    unlink $STOP;
    return if $kept;
    # 一覧に足せなければ、どこからも見えないログインを残さない
    remove_tree(encode_utf8($dir));
    die $problem if $problem;
  },
  cancel => sub { put($STOP, '') },
  use => sub {
    my ($folder) = @_;
    # 一覧に無かったものは、切り替えると分からなくなるので、先に残す
    change(sub { 1 });
    set_to(config_dir => $folder);
  },
  rename => sub {
    my ($folder, $name) = @_;
    $name =~ s/\s+/ /g;
    $name =~ s/^ | $//g;
    # 設定に書く形で、区切りやフォルダとして読まれるもの
    problem('account-name') if $name =~ m{[,=]|^[~/]};
    change(sub {
      # 同じ名前が 2 つあると、どちらか分からない
      problem('account-taken', name => $name) if $name ne '' && grep { $$_[0] ne $folder && $$_[1] eq $name } @rows;
      $$_[1] = $name for grep { $$_[0] eq $folder } @rows;
      1;
    });
  },
  # フォルダとログインは残す。使っていたものなら、普段のログインに戻す
  remove => sub {
    my ($folder) = @_;
    die "unknown: \n" if $folder eq '';
    change(sub {
      my ($current) = @_;
      @rows = grep { $$_[0] ne $folder } @rows;
      set_to(config_dir => '') if expand($current) eq expand($folder);
      1;
    });
    unlink saved_at($folder);
  },
  move => sub {
    my ($folder, $place) = @_;
    die "unknown: $place\n" unless $place =~ /^[1-9]\d*$/;
    change(sub {
      my ($row) = grep { $$_[0] eq $folder } @rows or return 0;
      @rows = grep { $_ != $row } @rows;
      splice @rows, $place - 1 > @rows ? scalar @rows : $place - 1, 0, $row;
      1;
    });
  },
);

run_main(sub {
  my ($name, @words) = (@ARGV, '', '', '')[0 .. 2];
  my $act = $DOING{$name} or die "unknown: $name\n";
  $act->(@words);
});
