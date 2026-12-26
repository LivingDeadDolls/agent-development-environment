#!/usr/bin/perl
# ページが、タブを閉じても覚えておくもの（一覧の見方など）。引数は、名前と、覚える JSON。JSON が無ければ、覚えたものを出す
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
require "$Bin/common.pl";
our ($DATA, $JSON);

run_main(sub {
  my ($name, $value) = @ARGV;
  die "unknown: $name\n" unless ($name // '') =~ /^[\w-]{1,40}$/;
  mkdir "$DATA/kept";
  my $place = "$DATA/kept/$name.json";
  binmode STDOUT;
  return print slurp($place) // '' unless defined $value;
  # 読めるものだけを覚える
  put($place, $JSON->encode($JSON->decode(encode_utf8($value))));
});
