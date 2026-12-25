#!/usr/bin/perl
# PR の下書き（題・本文・起点・下書きで作るか）を、エージェントが渡す。GitHub には何も書かない。作るのは、利用者がサイドパネルで押したとき。
#   draft <題> <本文> [--base <起点>] [--draft]   渡す。利用者が書いているものがあれば、そちらは残り、どちらを使うかは利用者が選ぶ
#   draft                                         今の下書き（利用者が書いているもの、無ければ渡したもの）を JSON で出す
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
use JSON::PP ();
use Time::HiRes 'time';
require "$Bin/common.pl";
our ($DATA, $JSON);

run_main(sub {
  my ($own, $handed) = map { "$DATA/kept/$_-" . draft_name(here()) . '.json' } qw(draft handed);
  binmode STDOUT;
  return print slurp($own) // slurp($handed) // '' unless @ARGV;
  mkdir "$DATA/kept";
  # 指定の無いものは入れない（使ったときに、利用者が選んだマージ先などを、元に戻さないように）
  my %draft = (at => time);
  my @words;
  while (@ARGV) {
    my $word = shift @ARGV;
    if ($word eq '--base') { $draft{base} = shift @ARGV // '' }
    elsif ($word eq '--draft') { $draft{draft} = JSON::PP::true }
    else { push @words, $word }
  }
  die t('draft-usage') . "\n" unless @words == 2;
  put($handed, $JSON->encode({ %draft, title => $words[0], body => $words[1] }));
  # サイドパネルは、勝手に切り替えない（どのタスクでも同じパネルなので、ほかのタスクで打っている途中かもしれない）
  app('notice', 'show', t('draft-ready'), '--detail', $words[0], '--task', env('TASK_ID')) if env('TASK_ID') ne '';
  print encode_utf8(t('draft-kept')), "\n";
});
