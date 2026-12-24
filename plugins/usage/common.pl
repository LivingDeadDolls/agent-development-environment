# 設定を読み、使用量を聞いて、保存しておく。ほかのスクリプトが、初めに読み込む。macOS に入っている Perl と、その標準の部品だけを使う
use strict;
use warnings;
use utf8;
use Digest::MD5 'md5_hex';
use Encode qw(decode_utf8 encode_utf8);
use Fcntl ':flock';
use IPC::Open2 'open2';
use JSON::PP 'decode_json';
use Time::Local 'timegm';

our %NAMES = (claude => 'Claude', codex => 'Codex');
binmode STDOUT, ':encoding(UTF-8)';
binmode STDERR, ':encoding(UTF-8)';
@ARGV = map { decode_utf8($_) } @ARGV;
my $data = $ENV{TASK_PLUGIN_DATA};
my $task = $ENV{TASK_ID};

sub slurp {
  my ($path) = @_;
  open my $in, '<:raw', $path or return undef;
  local $/;
  return scalar <$in>;
}

# 途中まで書いたものを読まれないように、書き終えてから名前を付ける
sub put {
  my ($path, $text) = @_;
  open my $out, '>:raw', "$path.$$" or die "$path: $!\n";
  print $out encode_utf8($text);
  close $out or die "$path: $!\n";
  rename "$path.$$", $path or die "$path: $!\n";
}

# 何分前に書いたものか。無ければ undef
sub age {
  my ($path) = @_;
  my $at = (stat $path)[9];
  return defined $at ? (time - $at) / 60 : undef;
}

sub recent {
  my ($path, $minutes) = @_;
  my $age = age($path);
  return defined $age && $age < $minutes;
}

# アプリの CLI。失敗したら、CLI が出した理由のまま終わる
sub app {
  open my $in, '-|', $ENV{TASK_CLI}, map { encode_utf8($_) } @_ or die "$ENV{TASK_CLI}: $!\n";
  my @lines = map { chomp; decode_utf8($_) } <$in>;
  close $in or exit 1;
  return @lines;
}

my $all = decode_json(slurp('texts.json'));
my $texts = $all->{ $ENV{TASK_LANGUAGE} // 'en' } // $all->{en};

sub t {
  my ($key, %values) = @_;
  return $texts->{$key} =~ s/\{(\w+)\}/$values{$1}/gr;
}

# 設定。実行ファイル・アカウントとその登録は、claude と codex のプラグインの設定に合わせる。
# タスクのプロジェクトで変えた値があれば、そちら
our $project;
($project) = map { $$_[1] } grep { $$_[0] eq $task } map { [split /\t/] } app('task', 'list') if defined $task;
# <プラグイン>.<項目> → [全体の値, このプロジェクトだけの値（無ければ undef）]
sub settings {
  my $plugins = JSON::PP->new->decode(join '', app('run', 'plugin.list', defined $project ? "{\"project\":$project}" : '{}'));
  return map { my $plugin = $_; map { ("$$plugin{id}.$$_{key}" => [@$_{qw(value own)}]) } @{ $$plugin{settings} } } @$plugins;
}
my %settings = settings();
sub setting {
  my ($service, $key) = @_;
  my ($everywhere, $here) = @{ $settings{"$service.$key"} // [] };
  return $here // $everywhere // '';
}

sub expand { return $_[0] =~ s/^~(?=\/|\z)/decode_utf8($ENV{HOME})/er }

# 設定でオンにしたもの
sub services { return grep { ($ENV{ 'PLUGIN_' . uc } // '') ne 'false' } qw(claude codex) }

# 登録したアカウント（「仕事=~/.claude-work, 個人=~/.claude-home」）を、[名前, 設定ディレクトリ] で
# 相対パスのものは除く（動かしたフォルダごとに、別の設定ディレクトリになる）
sub registered { return map { /^\s*([^=]*[^=\s])\s*=\s*(~?\/.*?)\s*\z/ ? [$1, $2] : () } split /,/, setting($_[0], 'accounts') }

# 使えるアカウントの設定ディレクトリ。登録したものと、使っているものと、指定なし
sub folders_of {
  my ($service) = @_;
  my %seen;
  return grep { !$seen{$_}++ } (map { $$_[1] } registered($service)), setting($service, 'config_dir'), '';
}

# アカウントの呼び名。登録していなければ、設定ディレクトリ。指定していなければ、空
sub name_of {
  my ($service, $folder) = @_;
  my ($name) = map { $$_[0] } grep { $$_[1] eq $folder } registered($service);
  return $name // $folder;
}

# 入っているコマンドの場所。無ければ undef。スクリプトの PATH には、利用者が .zshrc などで足した場所が無い
sub command_of {
  my ($service) = @_;
  my $set = expand(setting($service, 'command'));
  return -x $set ? $set : undef if $set ne '';
  my ($found) = grep { -x } map { "$_/$service" } "$ENV{HOME}/.local/bin", split /:/, $ENV{PATH};
  return $found if $found;
  # ログインシェルに聞くと .zshrc が動くので、見つけた場所も、見つからなかったことも、1 日覚えておく
  my $known = "$data/$service-command";
  chomp($found = slurp($known) // '');
  if (!recent($known, 1440) || ($found ne '' && !-x $found)) {
    # 別名や関数だと、場所が出ない。パイプで受けると、.zshrc が裏に残したもの（&）が終わるまで戻らない
    my $shell = fork // die "fork: $!\n";
    if (!$shell) {
      open STDOUT, '>', "$known.new";
      open STDERR, '>', '/dev/null';
      open STDIN, '<', '/dev/null';
      exec $ENV{SHELL} // '/bin/zsh', '-lic', "unalias $service; unset -f $service; command -v $service";
    }
    waitpid $shell, 0;
    $found = (split /\n/, slurp("$known.new") // '')[-1] // '';
    unlink "$known.new";
    $found = '' unless -x $found;
    put($known, "$found\n");
  }
  return $found eq '' ? undef : $found;
}

# 使用量の聞き方。送る行と、待つ返事と、付ける引数
my %ASKING = (
  claude => {
    # フックと MCP サーバーを動かさず、会話も残さない。skip_behaviors が無いと、過去の会話を全部調べて、30 秒ほどかかる
    lines => ['{"type":"control_request","request_id":"usage","request":{"subtype":"get_usage","skip_behaviors":true}}'],
    wanted => qr/"control_response"/,
    args => ['-p', '--setting-sources', 'user', '--settings', '{"disableAllHooks":true}', '--strict-mcp-config', '--no-session-persistence', '--input-format', 'stream-json', '--output-format', 'stream-json', '--verbose'],
    home => 'CLAUDE_CONFIG_DIR',
    # CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC は、使用量も取りに行かなくなるので使わない
    env => { DISABLE_AUTOUPDATER => 1, DISABLE_TELEMETRY => 1, DISABLE_ERROR_REPORTING => 1 },
  },
  codex => {
    lines => [
      '{"id":1,"method":"initialize","params":{"clientInfo":{"name":"usage","title":null,"version":"1.0.0"},"capabilities":null}}',
      '{"method":"initialized"}',
      '{"id":2,"method":"account/rateLimits/read"}',
    ],
    wanted => qr/"id":2\b/,
    args => ['app-server'],
    home => 'CODEX_HOME',
    env => {},
  },
);

# コマンドに聞いて、返事の行を返す。20 秒待って無ければ、あきらめる。自分の環境変数を変えるので、分けたプロセスで呼ぶ
sub ask {
  my ($service, $folder, $program) = @_;
  my ($lines, $wanted, $args, $home, $env) = @{ $ASKING{$service} }{qw(lines wanted args home env)};
  %ENV = (%ENV, %$env);
  $ENV{$home} = encode_utf8(expand($folder)) if $folder ne '';
  # npm で入れたものは、隣にある node で動く
  $ENV{PATH} = ($program =~ s/\/[^\/]*\z//r) . ":$ENV{PATH}";
  open STDERR, '>', '/dev/null';
  my $pid = open2(my $from, my $to, $program, @$args);
  $SIG{ALRM} = sub { kill 'KILL', $pid; exit 1 };
  $SIG{PIPE} = 'IGNORE';
  alarm 20;
  # 送り終えても閉じない。閉じると、返事の前に終わるものがある（codex）
  $to->autoflush(1);
  print $to "$_\n" for @$lines;
  while (my $line = <$from>) {
    next unless $line =~ $wanted;
    kill 'TERM', $pid;
    return $line;
  }
  return undef;
}

# 2031-01-03T00:05:00Z（秒の小数と、+09:00 の形もある）を、1970 年からの秒に
sub when {
  my ($text) = @_;
  my ($y, $m, $d, $H, $M, $S, $sign, $h, $min) = ($text // '') =~ /^(\d+)-(\d+)-(\d+)T(\d+):(\d+):(\d+)(?:\.\d+)?(?:Z|([+-])(\d\d):?(\d\d))\z/ or return undef;
  my $at = timegm($S, $M, $H, $d, $m - 1, $y);
  return $sign ? $at - "${sign}1" * ($h * 3600 + $min * 60) : $at;
}

# 返事を、枠の一覧にする。プランの枠が無ければ空、使えない返事なら undef。返事の形は、claude が公式の文書の SDKUsageReport
# （https://code.claude.com/docs/en/agent-sdk/typescript）の rate_limits、codex が `codex app-server generate-ts` の GetAccountRateLimitsResponse。
# 枠は { minutes: 長さ（分）, kind: 呼び名, name: 対象のモデルなど, percent: 使った割合, at: 戻る時刻（秒）, tone: 色 }。分からないものは null
my %READING = (
  claude => sub {
    my $report = $_[0]{response}{response};
    return [] if defined $$report{rate_limits_available} && !$$report{rate_limits_available};
    my $usage = $$report{rate_limits} or return undef;
    # limits が無い返事では、決まった名前の枠を見る
    my $limits = $$usage{limits} // [map { my ($kind, $window) = @$_; $window ? { kind => $kind, percent => $$window{utilization}, resets_at => $$window{resets_at} } : () } ['session', $$usage{five_hour}], ['weekly_all', $$usage{seven_day}]];
    my %minutes = (session => 300, weekly_all => 10080, weekly_scoped => 10080);
    my %tones = (warning => 'warning', critical => 'error');
    return [map { { minutes => $minutes{ $$_{kind} }, kind => $$_{kind}, name => $$_{scope}{model}{display_name} // $$_{scope}{surface}{display_name}, percent => $$_{percent} + 0, at => when($$_{resets_at}), tone => $tones{ $$_{severity} // '' } // '' } } @$limits];
  },
  codex => sub {
    my ($answer) = @_;
    return ($$answer{error}{message} // '') =~ /authentication required/ ? [] : undef if $$answer{error};
    my $limits = $$answer{result}{rateLimits} or return undef;
    # 色を決める値は返らないので、こちらで決める
    return [map { my $used = $$_{usedPercent}; { minutes => $$_{windowDurationMins}, kind => '', name => undef, percent => $used + 0, at => $$_{resetsAt}, tone => $used >= 100 ? 'error' : $used >= 80 ? 'warning' : '' } } grep { $_ } @$limits{qw(primary secondary)}];
  },
);

# アカウントの使用量を保存したファイル。実行ファイルを変えたら、聞き直す
sub place_of {
  my ($service, $folder) = @_;
  return "$data/$service-" . substr md5_hex(encode_utf8("$folder\n" . setting($service, 'command'))), 0, 12;
}

# アカウント（[サービス, 設定ディレクトリ] の一覧）の使用量を、保存したものが $minutes 分より古ければ、聞き直す。
# 取れなければ、隣の .failed に理由を残し、1 分は聞かない（0 分なら、いつでも聞く）
sub refresh {
  my ($minutes, @accounts) = @_;
  # 続けて呼ばれても、1 組ずつ調べる。待っていたものは、先のものが調べた結果を使う
  open my $lock, '>', "$data/lock" or die "$data/lock: $!\n";
  flock $lock, LOCK_EX;
  my @asking;
  for (@accounts) {
    my ($service, $folder) = @$_;
    my $place = place_of($service, $folder);
    next if recent($place, $minutes) || ($minutes && recent("$place.failed", 1));
    # 場所を調べるのは、分ける前に 1 回だけ
    my $program = command_of($service);
    if (!$program) {
      put("$place.failed", 'missing');
      next;
    }
    my $child = fork // die "fork: $!\n";
    if (!$child) {
      my $answer = ask($service, $folder, $program);
      my $windows = $answer && eval { $READING{$service}->(decode_json($answer)) };
      put($windows ? $place : "$place.failed", $windows ? JSON::PP->new->canonical->encode($windows) : 'failed');
      exit;
    }
    push @asking, [$child, $place];
  }
  for (@asking) {
    my ($child, $place) = @$_;
    waitpid $child, 0;
    # 返事が来ないまま、あきらめた
    put("$place.failed", 'failed') if $?;
  }
}

# 保存したもの。{ windows: 枠の一覧, at: 調べた時刻 } か、{ reason: 取れなかった理由（missing・failed） }。
# 一時的に取れないだけなら、前の値を 1 時間まで使い続ける
sub usage_of {
  my ($service, $folder) = @_;
  my $place = place_of($service, $folder);
  my $age = age($place);
  return { reason => slurp("$place.failed") // 'failed', windows => [] } if !defined $age || $age >= 60;
  my $windows = decode_json(slurp($place));
  # 調べた後に戻った枠
  @$_{qw(percent at tone)} = (0, undef, '') for grep { $$_{at} && $$_{at} <= time } @$windows;
  return { windows => $windows, at => int(time - $age * 60) };
}

# 使うアカウントを替える。次に開く会話から変わる。このプロジェクトだけのものを決めてあれば、それを替える。
# $from があれば、今もそれを使っているときだけ替え、替えたかを返す（調べている間に、利用者が選び直すことがある）
sub switch_to {
  my ($service, $folder, $from) = @_;
  %settings = settings();
  return 0 if defined $from && setting($service, 'config_dir') ne $from;
  my $here = $settings{"$service.config_dir"} // [];
  app('config', 'set', "plugins.$service.config_dir", $folder, defined $$here[1] ? ('--project', $project) : ());
  return 1;
}

# 時刻。今日でなければ、日付も付ける
sub clock {
  my ($at) = @_;
  my (undef, $min, $hour, $day, $month, $year) = localtime $at;
  my @now = localtime;
  my $time = sprintf '%d:%02d', $hour, $min;
  return "$day $month $year" eq "@now[3, 4, 5]" ? $time : sprintf '%d/%d %s', $month + 1, $day, $time;
}

# 枠の長さの単位（分）
my @UNITS = (['week', 10080], ['days', 1440], ['hours', 60], ['minutes', 1]);
sub title_of {
  my ($window) = @_;
  my ($minutes, $kind, $name) = @$window{qw(minutes kind name)};
  my $title = $kind;
  if ($minutes) {
    my ($unit) = grep { $$_[0] eq 'week' ? $minutes == $$_[1] : $minutes % $$_[1] == 0 } @UNITS;
    $title = t($$unit[0], n => $minutes / $$unit[1]);
  }
  return defined $name ? t('only', window => $title, name => $name) : $title;
}

# 使い切る時刻の見込みを出し始める割合。少ないうちは、大きく外れる
my $ENOUGH = 20;

# 枠 1 つを、行にする。title は枠の名前、mark は、均等に使ったときに今いるはずの所
sub row_of {
  my ($window) = @_;
  my ($percent, $at, $minutes) = @$window{qw(percent at minutes)};
  my $title = title_of($window);
  my ($used, $left) = map { sprintf '%.0f%%', $_ } $percent, 100 - $percent;
  my ($mark, $out);
  # 枠の長さより先に戻ると言われたら、数え方が分からない
  if ($at && $minutes && $at - time <= $minutes * 60) {
    $mark = 100 - ($at - time) / ($minutes * 60) * 100;
    $mark = 100 if $mark > 100;
    my $start = $at - $minutes * 60;
    # 今の速さで使い続けると、戻る前に使い切る
    $out = $start + (time - $start) * 100 / $percent if $percent >= $ENOUGH && $percent < 100 && $percent > $mark;
  }
  my $remaining = ($ENV{PLUGIN_REMAINING} // '') eq 'true';
  my $pace = $out ? t('pace', time => clock($out)) : undef;
  return {
    title => $title,
    value => join(' ・ ', $remaining ? t('left', left => $left) : $used, $at ? t('until', time => clock($at)) : ()),
    ratio => $remaining ? 100 - $percent : $percent,
    detail => join(t('gap'), t('used', window => $title, used => $used), $at ? t('resets', time => clock($at)) : (), $pace // ()),
    pace => $pace,
    tone => $$window{tone},
    mark => defined $mark && $remaining ? 100 - $mark : $mark,
  };
}

1;
