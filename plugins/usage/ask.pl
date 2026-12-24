# 標準入力の行をコマンドに送り、探している行が返ってきたら、それを出してコマンドを終える。20 秒待って無ければ、あきらめる。
# 使い方: perl ask.pl <探す行の正規表現> <コマンド>...
use strict;
use warnings;
use IPC::Open2;

my ($wanted, @command) = @ARGV;
my $pid = open2(my $from, my $to, @command);
$SIG{ALRM} = sub { kill 'KILL', $pid; exit 1 };
alarm 20;
# 送り終えても閉じない。閉じると、返事の前に終わるものがある（codex）
print $to $_ while <STDIN>;
while (<$from>) {
  next unless /$wanted/;
  print;
  kill 'TERM', $pid;
  exit;
}
exit 1;
