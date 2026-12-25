#!/usr/bin/perl
# ページが、タブを閉じても覚えておくもの（一覧の見方、書きかけなど）。引数は、名前と、
#   無し                                  覚えたものを出す
#   JSON                                  それを覚える
#   --rows '[[id, 値], …]'                 覚えた並びの、1 つずつを足す・替える（値が null なら外す）
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
require "$Bin/common.pl";
our ($DATA, $JSON);

run_main(sub {
  my ($name, $value, $rest) = @ARGV;
  # プロジェクトごとに覚えるもの
  if (defined $name && $name =~ s/^project://) {
    my ($task) = grep { $$_{id} eq env('TASK_ID') } @{ app_json('task', 'list') };
    $name .= '-' . ($task ? $$task{project} : 0);
  }
  die "unknown: $name\n" unless ($name // '') =~ /^[\w=-]{1,120}$/;
  mkdir "$DATA/kept";
  my $place = "$DATA/kept/$name.json";
  binmode STDOUT;
  return print slurp($place) // '' unless defined $value;
  return change_rows($place, @{ $JSON->decode(encode_utf8($rest // '[]')) }) if $value eq '--rows';
  # 送り終えて空になったもの
  return unlink $place if $value =~ /^(?:""|\[\]|null)$/;
  # 読めるものだけを覚える
  put($place, $JSON->encode($JSON->decode(encode_utf8($value))));
});
