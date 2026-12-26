#!/usr/bin/perl
# 新しいタスクの画面から、Issue を取り込む。GitHub には何も書かない。
#   list <言葉>       今いるリポジトリの、開いている Issue。番号でも、題の言葉でも探せる。URL なら、どのリポジトリのものでも。
#                     1 行に 1 つ「URL<タブ>題<タブ>#番号」（ほかのリポジトリのものは「持ち主/名前#番号」）
#   link <URL> <題>   TASK_ID のタスクに紐付ける
#   unlink <URL>      外す
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
require "$Bin/common.pl";
our $JSON;

sub found {
  my ($words) = @_;
  my ($host, $repo, $number) = $words =~ m{^\s*https://([^/\s]+)/([\w.-]+/[\w.-]+)/issues/(\d+)(?:[/?\#]\S*)?\s*$};
  # URL は、別のリポジトリのことも、プロジェクトが GitHub のものでないこともある
  my $here = defined $number ? eval { here() } // {} : here();
  ($number) = $words =~ /^\s*#?(\d+)\s*$/ unless defined $number;
  # 1 つを指して頼まれたものは、閉じていても出す
  if (defined $number) {
    ($host, $repo) = defined $host ? (lc $host, $repo) : @$here{qw(host repo)};
    problem('host', host => $host) unless known_host($host);
    my ($owner, $name) = split /\//, $repo;
    my ($said) = eval { graphql($host, [qw(issue part-issue)], { owner => $owner, name => $name, number => $number + 0, before => undef }, partial => ['repository', 'issue']) };
    if (defined $said) {
      my $one = $JSON->decode($said)->{data}{repository}{issue};
      my $same = $host eq ($$here{host} // '') && lc $repo eq lc($$here{repo} // '');
      return { %$one, from => $same ? '' : $repo };
    }
    # その番号が無いか、PR の番号
    return if ref $@ && $@->{kind} eq 'gone';
    die $@;
  }
  # 打った言葉は、検索の条件（repo: や OR など）として読ませない
  my $typed = join ' ', map { /[:()]|^-|^(?:OR|AND|NOT)$/ ? "\"$_\"" : $_ } grep { length } split /\s+/, $words =~ s/["\\]/ /gr;
  $typed .= ' in:title' if $typed ne '';
  my ($said) = graphql($$here{host}, 'issues', { words => "repo:$$here{repo} is:issue is:open sort:updated-desc $typed" });
  return grep { $_ && $$_{number} } @{ $JSON->decode($said)->{data}{search}{nodes} };
}

run_main(sub {
  my ($act, $word, $title) = map { $_ // '' } @ARGV[0 .. 2];
  if ($act eq 'list') {
    print encode_utf8(join("\t", $$_{url}, plain($$_{title}), ($$_{from} // '') . "#$$_{number}")), "\n" for found($word);
    return;
  }
  my $task = env('TASK_ID');
  my ($host, $repo, $number) = $word =~ m{^https://([^/]+)/([\w.-]+/[\w.-]+)/issues/(\d+)$} or problem('gone');
  my $first;
  my %link = (view => 'issue', host => lc $host, repo => $repo, number => $number + 0, title => $title);
  change_links(sub {
    my ($links) = @_;
    my @rest = grep { !same_link($_, \%link) } @{ $$links{$task} // [] };
    $$links{$task} = $act eq 'link' ? [\%link, @rest] : \@rest;
    $first = $$links{$task}[0];
  });
  # タブの名前になる
  app('task', 'label', $task, $first ? "#$$first{number}" : '');
});
