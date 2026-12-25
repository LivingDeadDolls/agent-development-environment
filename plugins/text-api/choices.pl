#!/usr/bin/perl
# 設定の選択肢を「値<タブ>表示名」で出す。引数は、設定の項目（service・model）
use strict;
use warnings;
use utf8;
use FindBin;
require "$FindBin::Bin/api.pl";

if ($ARGV[0] eq 'service') {
  my $other = env('TASK_LANGUAGE') eq 'ja' ? 'ほかの URL' : 'Another URL';
  print "openai\tOpenAI\nanthropic\tAnthropic\nopenrouter\tOpenRouter\nollama\tOllama\nother\t$other\n";
} else {
  print map { my $title = ($$_{display_name} // $$_{name} // $$_{id}) =~ s/\s+/ /gr; "$$_{id}\t$title\n" } models();
}
