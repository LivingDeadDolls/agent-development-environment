#!/usr/bin/perl
# GitHub のタブを開く。同じものを見せているタブが、このタスクにあれば、それを前に出す。
#   open                  PR と Issue の一覧
#   open <番号>           今のリポジトリの PR か Issue
#   open <URL>            ほかのリポジトリのものも
#   open '{ view: … }'    ページと探す画面（search.pl）が、決めた画面を開く。start があれば、タスクを始める画面まで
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
  my $one = about($word) // die t('open-usage') . "\n";
  return { map { $_ => $$one{$_} } qw(view host repo number) };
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
  my ($tab) = $$wanted{start} ? () : map { $$_{tab} } grep { ($$_{kind} // '') eq $KIND && $same->($_) } @{ app_json('tab', 'list', '--task', $task) };
  $tab //= app('tab', 'open', '--task', $task, '--kind', $KIND, '--data', decode_utf8($JSON->encode($wanted)));
  # 中のターミナルから呼ばれたときは、使っているタブを前に出したままにする
  app('tab', 'focus', $tab) if env('TASK_TAB') eq '';
  print "$tab\n";
});
