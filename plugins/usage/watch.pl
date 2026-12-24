#!/usr/bin/perl
# 上限に近づいたときと、達したときに、1 回ずつ知らせる。達したら、余裕のあるアカウントを勧める（設定でオンなら、自動で替える）。
# エージェントの返事が終わるたびに動くが、使用量を聞くのは 4 分に 1 回まで
use strict;
use warnings;
use utf8;
use Fcntl ':flock';
use FindBin '$Bin';
use JSON::PP;
use List::Util 'max';
chdir $Bin;
require './common.pl';
our %NAMES;

my $notify = ($ENV{PLUGIN_NOTIFY} // '') ne 'false';
my $automatic = ($ENV{PLUGIN_AUTO_SWITCH} // '') eq 'true';
exit unless $notify || $automatic;
sub show { my ($title, @detail) = @_; app('notice', 'show', $title, @detail ? ('--detail', join t('gap'), @detail) : ()) if $notify }
# エラーは、上限に達したからかもしれない
my $minutes = ($ENV{TASK_EVENT} // '') eq 'tab-error' ? 1 : 4;
refresh($minutes, map { [$_, setting($_, 'config_dir')] } services());

# 知らせたもの（枠 → 段階）。同じ枠のことを、いくつものタブから知らせないように
my $place = "$ENV{TASK_PLUGIN_DATA}/told.json";
open my $lock, '>', "$place.lock" or die "$place.lock: $!\n";
flock $lock, LOCK_EX;
my $told = decode_json(slurp($place) // '{}');
# 戻った枠のことは忘れる
delete $$told{$_} for grep { /(\d+)\z/ && $1 * 600 < time } keys %$told;

for my $service (services()) {
  my $folder = setting($service, 'config_dir');
  for my $window (@{ usage_of($service, $folder)->{windows} }) {
    my ($percent, $at, $tone) = @$window{qw(percent at tone)};
    my $level = $percent >= 100 ? 2 : $percent >= 80 || $tone ? 1 : 0;
    # 戻る時刻は、聞くたびに少しずれることがあるので、10 分ごとに丸める。分からなければ、1 日に 1 回
    my $key = join "\n", $service, $folder, $$window{kind}, $$window{minutes} // '', $$window{name} // '', int((($at // (int(time / 86_400) + 1) * 86_400) + 300) / 600) + 1;
    next if $level <= ($$told{$key} // 0);
    $$told{$key} = $level;
    my $what = { name => $NAMES{$service}, window => title_of($window) };
    if ($level == 1) {
      show(t('nearTitle', %$what), row_of($window)->{detail});
      next;
    }
    my ($next, $used) = spare($service, $folder);
    my $advice;
    if (defined $next) {
      my %account = (account => name_of($service, $next) || t('unset'), used => sprintf '%.0f%%', $used);
      switch_to($service, $next) if $automatic;
      $advice = t($automatic ? 'switched' : 'suggest', %account);
    }
    show(t('overTitle', %$what), $at ? t('resets', time => clock($at)) : (), $advice // ());
  }
}
put($place, JSON::PP->new->canonical->encode($told));

# 一番余裕のある、ほかのアカウントと、その使った割合。どれも残り少なければ、無し
sub spare {
  my ($service, $folder) = @_;
  # アカウントを分けていない人には、勧めない
  my @others = registered($service) ? grep { $_ ne $folder } folders_of($service) : ();
  refresh(4, map { [$service, $_] } @others);
  my @free;
  for (@others) {
    my $windows = usage_of($service, $_)->{windows};
    push @free, [$_, max(map { $$_{percent} } @$windows)] if @$windows;
  }
  my ($best) = sort { $$a[1] <=> $$b[1] } grep { $$_[1] < 80 } @free;
  return $best ? @$best : ();
}
