#!/usr/bin/perl
# PR を取り込むと競合するファイルを、1 行に 1 つ出す。引数は、マージ先のブランチと、PR の先端のコミット。
# GitHub は、どのファイルかを返さないので、手元の git で確かめる。作業フォルダも、ブランチも、書き換えない。
# 手元に無いコミットのことは分からないので、何も出さない（取ってくることもしない）
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
require "$Bin/common.pl";

run_main(sub {
  my ($base, $oid) = @ARGV;
  my $here = here();
  my $to = "refs/remotes/$$here{remote}/" . ($base // '');
  return unless ($oid // '') =~ /^[0-9a-f]{40,64}$/ && defined git('rev-parse', '-q', '--verify', "$to^{commit}") && defined git('rev-parse', '-q', '--verify', "$oid^{commit}");
  # 競合があると、終了コードは 1。git 2.38 より前には、この使い方が無い
  my ($code, $out) = run(['git', '-c', 'core.quotePath=false', 'merge-tree', '--write-tree', '--name-only', '--no-messages', $to, $oid]);
  return unless $code == 1;
  my (undef, @files) = split /\n/, decode_utf8($out);
  binmode STDOUT;
  print encode_utf8(join("\n", grep { $_ ne '' } @files)), "\n";
});
