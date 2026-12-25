#!/usr/bin/perl
# PR を見張る。失敗・コメント・競合が起きたら、そのタスクで動いているエージェントに伝える。GitHub には何も書かない。
#   watch                      見張っているもの。1 行に 1 つ「タスク<タブ>リポジトリ<タブ>番号」
#   watch <番号か URL>         今のタスクで見張り始める
#   watch <番号か URL> --off   やめる
#   watch --loop [秒]          裏で動く本体（watching.pl の keep_watching が呼ぶ）
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use Fcntl qw(LOCK_EX LOCK_NB);
use FindBin '$Bin';
require "$Bin/common.pl";
require "$Bin/watching.pl";
our $DATA;

# 続けて、コードが変わらないまま伝えてよい回数。エージェントとボットが、言い合いを続けないように
my $PATIENT = 10;
# 続けて見つからなければ、やめる回数
my $LOST = 5;

# 起きたことを、エージェントに伝えるもの（失敗・競合・書き込みを許された人のコメント）と、人に知らせるもの（終わったこと、ほかの人のコメント）に分ける
sub parted {
  my (@agent, @people);
  for (@_) {
    my ($kind, @some) = @$_;
    if ($kind eq 'talks') {
      my @known = grep { $$_{known} } @some;
      push @agent, ['talks', @known] if @known;
      push @people, ['talks', grep { !$$_{known} } @some] if @known < @some;
    } elsif ($kind =~ /^(?:failed|conflict)$/) { push @agent, $_ }
    else { push @people, $_ }
  }
  return (\@agent, \@people);
}

# そのタスクで動いているエージェントに送り、人に知らせる。エージェントがいなければ、どれも人に。
# 送れなければ（確認待ち、利用者が打っている途中など）、何もせずに偽
sub hand {
  my ($one, $now, @news) = @_;
  my ($agent, $people) = parted(@news);
  my ($running) = @$agent ? running_agents() : {};
  my @tabs = @{ $$running{ $$one{task} } // [] };
  # 見張りを頼んだものがまだ動いていれば、それにだけ
  my @asked = grep { $$_{tab} eq ($$one{tab} // '') } @tabs;
  @tabs = @asked if @asked;
  if (@$agent && @tabs) {
    my ($tab) = grep { ($$_{status} // '') ne 'blocked' } @tabs or return 0;
    eval { app('tab', 'prompt', '--idle', $$tab{tab}, '--', t('watch-ask') . "\n\n" . tell_of($one, $now, @$agent)); 1 } or return 0;
  } else { $people = \@news }
  notify($one, $now, @$people);
  return 1;
}

# 人に知らせる
sub notify {
  my ($one, $now, @news) = @_;
  my @lines = map { my ($kind, @some) = @$_; my $word = $kind eq 'talks' ? 'any' : $kind; t("watch-$word", count => scalar @some) } @news;
  app('notice', 'show', t('about-pull', number => $$one{number}) . ": $$now{title}", '--detail', join("\n", @lines), '--task', $$one{task}) if @lines;
}

# 見張っているもの 1 つを見る。返すのは、覚え直すもの。もう見張らないなら undef
sub check {
  my ($one) = @_;
  # アカウントは、見張り始めたタスクのもの
  local $ENV{PLUGIN_CONFIG_DIR} = encode_utf8($$one{account} // '');
  my $title = t('about-pull', number => $$one{number});
  my $now = eval { look($one) };
  # つながらないときや、上限に当たったときは、次に。見つからないのが続いたら（アカウントを替えた間だけのことがある）、知らせてやめる
  if (!$now) {
    return $one unless ref $@ && $@->{kind} eq 'gone';
    my $lost = ($$one{lost} // 0) + 1;
    return { %$one, lost => $lost } if $lost < $LOST;
    app('notice', 'show', $title, '--detail', t('watch-lost'), '--task', $$one{task});
    return undef;
  }
  my @news = $$one{seen} ? news($$one{seen}, $now) : ();
  my $seen = seen_of($now, $$one{seen});
  if (@news && !hand($one, $now, @news)) {
    # 送れなかったことは、次に見たときに、もう一度伝える。利用者には、先に 1 回だけ知らせておく
    notify($one, $now, @news) unless $$one{held};
    return { %$one, held => 1 };
  }
  return undef if $$now{state} ne 'OPEN';
  my ($told) = map { scalar @$_ } parted(@news);
  my $quiet = !$told ? $$one{quiet} // 0 : ($$one{seen} // {})->{head} && $$one{seen}{head} eq $$now{head} ? ($$one{quiet} // 0) + 1 : 1;
  if ($quiet >= $PATIENT) {
    app('notice', 'show', t('about-pull', number => $$one{number}) . ": $$now{title}", '--detail', t('watch-tired', count => $PATIENT), '--task', $$one{task});
    return undef;
  }
  return { %$one, seen => $seen, quiet => $quiet, lost => 0, held => 0 };
}

sub loop {
  my ($gap) = @_;
  open my $turn, '>>', "$DATA/.watching" or return;
  flock $turn, LOCK_EX | LOCK_NB or return;
  while (1) {
    # アプリが終わったか、プラグインが無効になったら、やめる。覚えてあるので、次に開いたときに、続きから見張る
    my %there = map { $$_{id} => 1 } eval { @{ app_json('task', 'list') } } or return;
    return unless grep { $$_{id} eq 'github' && $$_{enabled} } @{ app_json('plugin', 'list') };
    my $all = watches();
    return unless %$all;
    for my $name (sort keys %$all) {
      my $next = $there{ $$all{$name}{task} } ? eval { check($$all{$name}) } : undef;
      print STDERR encode_utf8(reason($@)), "\n" if $@;
      # 見ている間に、利用者がやめたものは、戻さない
      change_json(watch => sub { my ($now) = @_; return unless $$now{$name}; if ($next) { $$now{$name} = $next } else { delete $$now{$name} } }) unless $@;
    }
    sleep $gap;
  }
}

run_main(sub {
  my ($word, @rest) = @ARGV;
  return loop($rest[0] // 90) if ($word // '') eq '--loop';
  if (!defined $word) {
    print encode_utf8(join("\t", @$_{qw(task repo number)})), "\n" for map { watches()->{$_} } sort keys %{ watches() };
    return;
  }
  my $task = env('TASK_ID');
  die t('no-task') . "\n" if $task eq '';
  my $off = @rest && $rest[0] eq '--off';
  my $one = @rest > ($off ? 1 : 0) ? undef : named($word);
  die t('watch-usage') . "\n" unless $one;
  my %watch = (%$one, task => $task + 0, tab => env('TASK_TAB'), account => env('PLUGIN_CONFIG_DIR'));
  # 今あるものは、もう知っているので、伝えない。これから起きることだけ
  $watch{seen} = seen_of(look(\%watch)) unless $off;
  change_json(watch => sub { my ($all) = @_; my $name = watch_name($task, $one); if ($off) { delete $$all{$name} } else { $$all{$name} = \%watch } });
  # 間隔を渡すのは、試験のときだけ
  keep_watching($ENV{WATCH_PACE} // ());
  print encode_utf8(t($off ? 'watch-off' : 'watch-on', number => $$one{number})), "\n";
});
