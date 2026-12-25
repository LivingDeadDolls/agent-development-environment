#!/usr/bin/perl
# PR に何かが起きるまで待ち、起きたことを出す。エージェントが、自分で打って待つ。GitHub には何も書かない。
#   wait [<番号か URL>] [--until checks|review|merged] [--seconds <秒>]
#     番号を書かなければ、今いるブランチの PR。--until を付けなければ、チェックの終わり・失敗、コメント、競合、マージのどれか。
#     checks は、今のコミットのチェックが全部終わるまで（もう終わっていれば、すぐ）。待つのは、書かなければ 600 秒、長くて 1 時間
#     続けて待つと、前に待ち終わった後に届いたものも出す（--until を付けないとき）
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
require "$Bin/common.pl";
require "$Bin/watching.pl";
our $JSON;

# 今いるブランチの、開いている PR。無ければ、このブランチでつないだもの（page/pull.js の pullOf と同じ順）
sub here_pull {
  my $here = here();
  return { host => $$here{host}, repo => $$here{repo}, number => $$here{pull} } if $$here{pull};
  my ($owner, $name) = split /\//, $$here{repo};
  my ($said) = graphql($$here{host}, [\'query ($owner: String!, $name: String!, $branch: String!) { repository(owner: $owner, name: $name) { pullRequests(headRefName: $branch, states: OPEN, first: 5) { nodes { number headRepositoryOwner { login } } } } }'], { owner => $owner, name => $name, branch => $$here{head} });
  my ($from) = split /\//, $$here{from};
  my ($pull) = grep { lc(($$_{headRepositoryOwner} // {})->{login} // '') eq lc $from } @{ $JSON->decode($said)->{data}{repository}{pullRequests}{nodes} };
  return { host => $$here{host}, repo => $$here{repo}, number => $$pull{number} } if $pull;
  my ($linked) = grep { $$_{view} eq 'pull' && !$$_{off} && ($$_{branch} // '') eq $$here{branch} } @{ links()->{ env('TASK_ID') } // [] };
  return $linked;
}

run_main(sub {
  my ($word, $until, $seconds) = (undef, '', 600);
  while (@ARGV) {
    my $next = shift @ARGV;
    if ($next eq '--until') { $until = shift @ARGV // '-' }
    elsif ($next eq '--seconds') { $seconds = shift @ARGV // '-' }
    elsif (!defined $word && $next !~ /^-/) { $word = $next }
    else { $until = '-' }
  }
  die t('wait-usage') . "\n" if $until !~ /^(?:|checks|review|merged)$/ || $seconds !~ /^\d+$/;
  my $one = defined $word ? named($word) // die t('wait-usage') . "\n" : here_pull() // die t('no-pull') . "\n";
  my $end = time + ($seconds > 3600 ? 3600 : $seconds);
  my $name = watch_name(env('TASK_ID'), $one);
  # 1 日より前のものは、もう古い
  my $waited = $until ? undef : read_json('waited')->{$name};
  my ($began, $now, $before) = (time, undef, $waited && $$waited{at} > time - 86400 ? $$waited{seen} : undef);
  my $remember = sub {
    change_json(waited => sub {
      my ($all) = @_;
      delete $$all{$_} for grep { $$all{$_}{at} < time - 86400 } keys %$all;
      $$all{$name} = { at => time, seen => $before };
    }) if $before && !$until;
  };
  binmode STDOUT;
  while (1) {
    # 上限に当たったときや、つながらないときは、戻るのを待つ
    my $next = eval { look($one) };
    my $problem = $@;
    if ($next) {
      $now = $next;
      $before //= seen_of($now);
      my @news = news($before, $now);
      # プッシュしたばかりだと、まだ 1 つも並んでいない
      if ($until eq 'checks' && !$$now{running} && ($$now{passed} || @{ $$now{failed} } || time - $began >= 60)) {
        @news = @{ $$now{failed} } ? (['failed', @{ $$now{failed} }]) : $$now{passed} ? (['passed']) : (['none']);
      } elsif ($until) {
        my %wanted = map { $_ => 1 } 'merged', 'closed', $until eq 'review' ? 'talks' : ();
        @news = grep { $wanted{ $$_[0] } } @news;
      }
      @news = ([lc $$now{state}]) if $$now{state} ne 'OPEN';
      # 前に落ちていたものが通ったときなどに、次の失敗に気づけるように
      $before = seen_of($now, $before) if !$until;
      if (@news) {
        $remember->();
        return print encode_utf8(tell_of($one, $now, @news));
      }
    } else {
      die $problem if !ref $problem || $$problem{kind} !~ /^(?:limited|offline|busy|late)$/;
    }
    my $left = $end - time;
    last if $left <= 0;
    my $gap = ref $problem && $$problem{until} ? $$problem{until} - time : $now && $$now{running} ? 30 : 60;
    # 試験では、短くする
    $gap = $ENV{WATCH_PACE} if $ENV{WATCH_PACE};
    sleep($gap < 1 ? 1 : $gap < $left ? $gap : $left);
  }
  $remember->();
  print encode_utf8(t('wait-nothing', number => $$one{number})), "\n";
});
