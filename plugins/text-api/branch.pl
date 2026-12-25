#!/usr/bin/perl
# タスクの名前（引数）から、ブランチの名前を付ける。何も出さなければ、アプリが付ける
use strict;
use warnings;
use utf8;
use FindBin;
require "$FindBin::Bin/api.pl";

exit unless env('PLUGIN_NAME_BRANCHES') eq 'true' && length env('PLUGIN_MODEL');
my $how = 'Name a git branch for the task title in the material. Reply with one branch name only: <type>/<2-4 english words in kebab-case>. The type is one of feat, fix, docs, refactor, chore. Lowercase ASCII, at most 40 characters.';
my $name = write_text($how, $ARGV[0]);
# 名前ではないもの（断りの文など）は使わない
exit 1 if $name =~ m{[^a-z0-9/-]};
print "$name\n";
