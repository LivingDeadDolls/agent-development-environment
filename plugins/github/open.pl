#!/usr/bin/perl
# GitHub のタブを開く。同じものを見せているタブが、このタスクにあれば、それを前に出す。
#   open                  PR と Issue の一覧
#   open <番号>           今のリポジトリの PR か Issue
#   open <URL>            ほかのリポジトリのものも
#   open '{ view: … }'    ページが、決めた画面を開く
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
require "$Bin/common.pl";
our $JSON;

my $KIND = 'github.main';

sub wanted {
  my ($word) = @_;
  return { view => 'list' } unless defined $word;
  return $JSON->decode(encode_utf8($word)) if $word =~ /^\{/;
  my ($host, $repo, $number);
  if (($host, $repo, $number) = $word =~ m{^https://([^/]+)/([\w.-]+/[\w.-]+)/(?:pull|issues)/(\d+)(?:[/?#].*)?$}) { }
  elsif (($number) = $word =~ /^#?(\d+)$/) { ($host, $repo) = @{ here() }{qw(host repo)} }
  else { die t('open-usage') . "\n" }
  # 番号だけでは、PR か Issue か分からない
  my ($owner, $name) = split /\//, $repo;
  my ($said) = graphql($host, [\'query ($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { issueOrPullRequest(number: $number) { __typename } } }'], { owner => $owner, name => $name, number => $number + 0 });
  my $pull = $JSON->decode($said)->{data}{repository}{issueOrPullRequest}{__typename} eq 'PullRequest';
  return { view => $pull ? 'pull' : 'issue', host => $host, repo => $repo, number => $number + 0 };
}

run_main(sub {
  my $task = env('TASK_ID');
  die t('no-task') . "\n" if $task eq '';
  my $wanted = wanted(@ARGV);
  # 見せているものは、ページがタブに覚えている
  my $same = sub {
    my $data = $_[0]{data};
    return ref $data eq 'HASH' && !grep { ($$data{$_} // '') ne ($$wanted{$_} // '') } qw(view host repo number);
  };
  my ($tab) = map { $$_{tab} } grep { ($$_{kind} // '') eq $KIND && $same->($_) } @{ app_json('tab', 'list', '--task', $task) };
  $tab //= app('tab', 'open', '--task', $task, '--kind', $KIND, '--data', decode_utf8($JSON->encode($wanted)));
  # 中のターミナルから呼ばれたときは、使っているタブを前に出したままにする
  app('tab', 'focus', $tab) if env('TASK_TAB') eq '';
  print "$tab\n";
});
