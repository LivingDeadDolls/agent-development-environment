#!/usr/bin/perl
# タスクに、PR と Issue をつなぐ。GitHub には何も書かない。
#   link                          今のタスクにつながっているもの。1 行に 1 つ「種類<タブ>リポジトリ<タブ>番号<タブ>題」
#   link <番号か URL>             つなぐ
#   link <番号か URL> --remove    外す。ブランチから見つかった PR も、このタスクでは出さなくなる
#   link <番号か URL> --tasks     つながっているか、そのブランチで作業しているタスク。1 行に 1 つ「タスク<タブ>名前<タブ>フォルダ<タブ>動いているエージェントのタブ…」
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
use JSON::PP ();
require "$Bin/common.pl";

sub line { print encode_utf8(join("\t", map { plain($_) } @_)), "\n" }

run_main(sub {
  my ($how) = grep { /^--/ } @ARGV;
  my @words = grep { !/^--/ } @ARGV;
  my $task = env('TASK_ID');
  die t('link-usage') . "\n" if @words > 1 || (defined $how && (!@words || $how !~ /^--(?:remove|tasks)$/));
  die t('no-task') . "\n" if $task eq '' && ($how // '') ne '--tasks';
  if (!@words) {
    line(@$_{qw(view repo number title)}) for grep { !$$_{off} } @{ links()->{$task} // [] };
    return;
  }
  my $one = about($words[0]) // die t('link-usage') . "\n";
  if (($how // '') eq '--tasks') {
    my $links = links();
    my %tabs;
    push @{ $tabs{ $$_{tab} =~ s/\..*//r } }, $$_{tab} for grep { ($$_{status} // '') ne '' } @{ app_json('tab', 'list') };
    for my $row (@{ app_json('task', 'list') }) {
      my ($found) = grep { same_link($_, $one) } @{ $$links{ $$row{id} } // [] };
      # 自分の worktree で作業しているものだけ、ブランチで見分けられる
      my $folder = $$row{folder} // '';
      my $own = !$found && defined $$one{branch} && $folder ne '' && chdir $folder && (git('symbolic-ref', '--short', '-q', 'HEAD') // '') eq $$one{branch} && do { my $here = eval { here() }; $here && $$here{host} eq $$one{host} && lc $$here{repo} eq lc $$one{repo} };
      line(@$row{qw(id title)}, $folder, @{ $tabs{ $$row{id} } // [] }) if $found ? !$$found{off} : $own;
    }
    return;
  }
  my %link = map { $_ => $$one{$_} } qw(view host repo number title);
  $link{branch} = git('symbolic-ref', '--short', '-q', 'HEAD') if $link{view} eq 'pull';
  change_links(sub {
    my ($links) = @_;
    my @rest = grep { !same_link($_, \%link) } @{ $$links{$task} // [] };
    # PR は、ブランチからも見つかるので、外したことを覚える
    $$links{$task} = !defined $how ? [\%link, @rest] : $link{view} eq 'pull' ? [@rest, { %link, off => JSON::PP::true }] : \@rest;
  });
  line(@link{qw(view repo number title)});
});
