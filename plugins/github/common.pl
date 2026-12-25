# gh と git とアプリの CLI を動かし、返事を保存しておく。ほかのスクリプトが、初めに読み込む。
# macOS に入っている Perl と、その標準の部品だけを使う。今いるフォルダは、呼んだタスクのもの。
use strict;
use warnings;
use utf8;
use Digest::MD5 'md5_hex';
use Encode qw(decode_utf8 encode_utf8);
use Fcntl 'LOCK_EX';
use File::Basename 'dirname';
use JSON::PP ();
use POSIX ();
use Time::Local 'timegm';

# 中では、いつも文字で扱う。バイトなのは、コマンドの出力と、ファイルの中身だけ
@ARGV = map { decode_utf8($_) } @ARGV;
sub env { return decode_utf8($ENV{ $_[0] } // '') }
our $DATA = env('TASK_PLUGIN_DATA');
our $JSON = JSON::PP->new->canonical->utf8;
my $HERE = dirname(__FILE__);
# gh が、入力を待って止まったり、版の知らせや色を混ぜたりしないように
my %QUIET = (GH_PROMPT_DISABLED => 1, GH_NO_UPDATE_NOTIFIER => 1, GH_NO_EXTENSION_UPDATE_NOTIFIER => 1, NO_COLOR => 1, GIT_TERMINAL_PROMPT => 0);

sub slurp {
  my ($path) = @_;
  open my $in, '<:raw', $path or return undef;
  local $/;
  return scalar <$in>;
}

# 途中まで書いたものを読まれないように、書き終えてから名前を付ける。$bytes は、文字ではなくバイト
sub put {
  my ($path, $bytes) = @_;
  open my $out, '>:raw', "$path.$$" or die "$path: $!\n";
  print $out $bytes;
  close $out or die "$path: $!\n";
  rename "$path.$$", $path or die "$path: $!\n";
}

# 覚えた並び（JSON の配列）の、1 つずつを足す・替える・外す。@some は [id, 値（外すなら undef）]。
# 2 つのタブが同時に足しても、送り終えたものを消している間に足しても、どちらも効くように、順番に行う
sub change_rows {
  my ($place, @some) = @_;
  open my $turn, '>', dirname($place) . '/.turn' or die "$place: $!\n";
  flock $turn, LOCK_EX;
  my @rows = @{ $JSON->decode(slurp($place) // '[]') };
  for (@some) {
    my ($id, $row) = @$_;
    my ($at) = grep { $rows[$_]{id} eq $id } 0 .. $#rows;
    if (!$row) { splice @rows, $at, 1 if defined $at }
    elsif (defined $at) { $rows[$at] = $row }
    else { push @rows, $row }
  }
  return @rows ? put($place, $JSON->encode(\@rows)) : unlink $place;
}

# 何秒前に書いたものか。無ければ undef
sub age {
  my ($path) = @_;
  my $at = (stat $path)[9];
  return defined $at ? time - $at : undef;
}

sub fresh {
  my ($path, $seconds) = @_;
  my $age = age($path);
  return defined $age && $age < $seconds;
}

my $all = $JSON->decode(slurp("$HERE/texts.json"));
my $texts = $all->{ env('TASK_LANGUAGE') } // $all->{en};

# 文。{名前} に値を入れる。{count|file|files} は、count が 1 かどうかで選ぶ（page/base.js の t と同じ）
sub t {
  my ($key, %values) = @_;
  return $texts->{$key} =~ s/\{(\w+)(?:\|([^|}]*)\|([^|}]*))?\}/defined $2 ? ($values{$1} == 1 ? $2 : $3) : $values{$1}/ger;
}

# できなかった理由。kind は texts.json の「problem-<kind>」。ページは、kind を見て次にすることを出す
sub problem {
  my ($kind, %more) = @_;
  die { kind => $kind, %more };
}

# 理由を、1 つの文にする
sub reason {
  my ($problem) = @_;
  return $problem =~ s/\s+\z//r unless ref $problem;
  my %values = map { $_ => $$problem{$_} // '' } keys %$problem;
  $values{time} = clock($$problem{until}) if $$problem{until};
  return t("problem-$$problem{kind}", %values);
}

# スクリプトの中身を動かし、できなければ、理由を標準エラー出力に書いて終わる
sub run_main {
  my ($main) = @_;
  return if eval { $main->(); 1 };
  print STDERR encode_utf8(reason($@)), "\n";
  exit 1;
}

# コマンドを動かし、終了コード・標準出力・標準エラー出力（バイト）を返す。input は標準入力、limit は待つ秒数、env は足す環境変数
sub run {
  my ($command, %how) = @_;
  my ($in, $out, $err) = map { open my $file, '+>:raw', undef or die "a temporary file: $!\n"; $file } 1 .. 3;
  if (defined $how{input}) {
    print $in $how{input};
    seek $in, 0, 0;
  }
  my $pid = fork // die "fork: $!\n";
  if (!$pid) {
    # 時間切れのとき、中で動かしたものごと止められるように
    setpgrp;
    open STDIN, '<&', $in;
    open STDOUT, '>&', $out;
    open STDERR, '>&', $err;
    %ENV = (%ENV, %QUIET, map { encode_utf8($_) } %{ $how{env} // {} });
    my @words = map { encode_utf8($_) } @$command;
    { no warnings 'exec'; exec { $words[0] } @words }
    print STDERR "$words[0]: $!\n";
    POSIX::_exit(127);
  }
  my $late;
  local $SIG{ALRM} = sub { $late = 1; kill '-KILL', $pid };
  alarm($how{limit} // 30);
  waitpid $pid, 0;
  my $code = $? & 127 ? 128 + ($? & 127) : $? >> 8;
  alarm 0;
  problem('late', command => $$command[0] =~ s/.*\///r) if $late;
  seek $_, 0, 0 for $out, $err;
  local $/;
  return ($code, scalar(<$out>) // '', scalar(<$err>) // '');
}

# 見るだけの git。リポジトリの設定に書かれたプログラムを動かさず、ロックも取らない。失敗したら undef
sub git {
  my ($code, $out) = run(['git', '--no-pager', '--no-optional-locks', '-c', 'core.fsmonitor=false', '-c', 'log.showSignature=false', @_]);
  return $code ? undef : decode_utf8($out) =~ s/\n\z//r;
}

# アプリの CLI。失敗したら、CLI が出した理由のまま終わる。待つ秒数は、時間のかかるものを頼む所で延ばす
our $PATIENCE = 120;
sub app {
  my ($code, $out, $err) = run([env('TASK_CLI'), @_], limit => $PATIENCE);
  die decode_utf8($err) if $code;
  return decode_utf8($out) =~ s/\n\z//r;
}
sub app_json { return $JSON->decode(encode_utf8(app(@_, '--json') || '[]')) }

# 動いているエージェントのタブ { タスクの番号 → [{ tab, name, status }] } と、始められるエージェント [{ id, name, prompt, chat }]。
# prompt はターミナルで、chat は会話で始められるもの
sub running_agents {
  my @plugins = grep { $$_{enabled} } @{ app_json('plugin', 'list') };
  my (@agents, %name);
  for my $plugin (@plugins) {
    my $prompt = grep { $$_{prompt} } @{ $$plugin{commands} // [] };
    next unless $prompt || $$plugin{agent};
    push @agents, { id => $$plugin{id}, name => $$plugin{name}, prompt => $prompt ? JSON::PP::true : JSON::PP::false, chat => $$plugin{agent} ? JSON::PP::true : JSON::PP::false };
    # 指示を受け取れるのは、指示を付けて始められるものだけ
    $name{$_} = $$plugin{name} for $prompt ? @{ $$plugin{programs} // [] } : ();
  }
  my %talks = map { ($$_{tab} // '') => $_ } @{ app_json('chat', 'list') };
  my %tabs;
  for my $tab (@{ app_json('tab', 'list') }) {
    my $talk = $talks{ $$tab{tab} };
    my ($agent) = $talk ? grep { $$_{id} eq ($$talk{agent} // '') } @agents : ();
    my $name = $talk ? $$talk{title} || ($agent ? $$agent{name} : t('chat')) : $name{ $$tab{command} // '' } // next;
    my ($task) = split /\./, $$tab{tab};
    push @{ $tabs{$task} }, { tab => $$tab{tab}, name => ($$tab{label} // '') eq '' ? $name : "$name $$tab{label}", status => $$tab{status} };
  }
  return (\%tabs, \@agents);
}

sub expand { return $_[0] =~ s/^~(?=\/|\z)/env('HOME')/er }

# ログインシェルに聞いた答えの、最後の行。.zshrc が動くので、続けて何度も聞かない
sub ask_shell {
  my ($line) = @_;
  # 出力をファイルで受けるので、.zshrc が裏に残したもの（&）が終わるのを待たない
  my (undef, $out) = run([env('SHELL') || '/bin/zsh', '-lic', $line], limit => 20);
  return decode_utf8((split /\n/, $out)[-1] // '');
}

# gh の場所。スクリプトの PATH には、利用者が .zshrc などで足した場所が無い
sub gh_path {
  my $set = expand(env('PLUGIN_COMMAND'));
  if ($set ne '') {
    problem('misplaced', place => $set) unless -x $set;
    return $set;
  }
  my ($found) = grep { -x } map { "$_/gh" } split /:/, env('PATH');
  return $found if $found;
  my $known = "$DATA/gh-command";
  # 見つからなかったことも、10 分は覚えておく
  my $place = decode_utf8(slurp($known) // '');
  if (!fresh($known, $place eq '' ? 600 : 86400) || ($place ne '' && !-x $place)) {
    $place = ask_shell('command -v gh');
    $place = '' unless $place =~ /^\// && -x $place;
    put($known, encode_utf8($place));
  }
  problem('missing') if $place eq '';
  return $place;
}

# どのアカウントで見るか。gh の設定のフォルダで分ける（トークンは読まない）
sub account { return env('PLUGIN_CONFIG_DIR') eq '' ? {} : { GH_CONFIG_DIR => expand(env('PLUGIN_CONFIG_DIR')) } }

# リモートの URL から、ホストと「持ち主/名前」。GitHub の形でなければ、空のリスト
sub repo_of {
  my ($url) = @_;
  my ($how, $host, $path) = $url =~ m{^(https?|ssh|git)://(?:[^@/]*@)?([^/:]+)(?::\d+)?/+(.+)$}i;
  # git@github.com:持ち主/名前 の形
  ($how, $host, $path) = ('ssh', $url =~ m{^(?:[^@/:]+@)?([^/:]+):(?!/)(.+)$}) unless defined $how;
  return unless defined $path;
  $path =~ s{/+$}{};
  $path =~ s{\.git$}{};
  return unless $path =~ m{^[\w.-]+/[\w.-]+$};
  $host = lc $host;
  # アカウントを分けるための別名（github.com-work など）は、ssh の設定を見ないと分からない
  if (lc $how eq 'ssh' && $host ne 'github.com') {
    my (undef, $said) = run(['ssh', '-G', $host], limit => 5);
    $host = lc $1 if $said =~ /^hostname (\S+)$/m;
  }
  $host = 'github.com' if $host =~ /^(?:ssh|www)\.github\.com$/;
  return ($host, $path);
}

# 今いるフォルダの場所。host と repo（持ち主/名前）は PR を出す先、head… は今のブランチを送る先
sub here {
  problem('folder') unless defined git('rev-parse', '--is-inside-work-tree');
  my (%fetch, %push);
  for (split /\n/, git('remote', '-v') // '') {
    $fetch{$1} = $2 if /^(\S+)\t(.+) \(fetch\)/;
    $push{$1} = $2 if /^(\S+)\t(.+) \(push\)/;
  }
  my %config;
  for (split /\n/, git('config', '--get-regexp', '^(remote\.(.*\.gh-resolved|pushdefault)|branch\..*\.(remote|pushremote|merge|gh-merge-base))$') // '') {
    my ($key, $value) = split / /, $_, 2;
    $config{$key} = $value;
  }
  # gh repo set-default で決めたものがあれば、それ。無ければ gh と同じ順
  my ($chosen) = grep { defined $config{"remote.$_.gh-resolved"} } sort keys %fetch;
  my ($base) = grep { defined $_ && defined $fetch{$_} } $chosen, 'upstream', 'github', 'origin', sort keys %fetch;
  problem('remote') unless defined $base;
  my ($host, $repo) = repo_of($fetch{$base});
  my $resolved = $config{"remote.$base.gh-resolved"} // 'base';
  $repo = $1 if $resolved =~ m{([\w.-]+/[\w.-]+)$};
  problem('host', host => $host // $fetch{$base} =~ s{//[^@/]*@}{//}r) unless defined $repo && known_host($host);

  my $branch = git('symbolic-ref', '--short', '-q', 'HEAD') // '';
  # git push が送る先。別の名前で送る設定（push.default = upstream など）もある
  my $sent = git('rev-parse', '--symbolic-full-name', '@{push}') // '';
  my ($to) = grep { $sent =~ m{^refs/remotes/\Q$_\E/} } sort keys %fetch;
  my $head = defined $to ? substr($sent, length "refs/remotes/$to/") : $branch;
  # 分からないか、main から作っただけのブランチ（上流が main になっている）なら、同じ名前で、自分のほうへ送る
  if (!defined $to || ($head ne $branch && (git('symbolic-ref', '--short', '-q', "refs/remotes/$to/HEAD") // '') eq "$to/$head")) {
    my $same = ($config{"branch.$branch.merge"} // '') eq "refs/heads/$branch" ? $config{"branch.$branch.remote"} : undef;
    $to = $config{"branch.$branch.pushremote"} // $config{'remote.pushdefault'} // $same // '';
    $to = defined $fetch{origin} ? 'origin' : $base if $to eq '' || $to eq '.';
    $head = $branch;
  }
  my (undef, $from) = repo_of($push{$to} // $to);
  my ($pull) = ($config{"branch.$branch.merge"} // '') =~ m{^refs/pull/(\d+)/head$};
  return { host => $host, repo => $repo, remote => $base, branch => $branch, to => $to, head => $head, from => $from // $repo, pull => $pull && $pull + 0, base => $config{"branch.$branch.gh-merge-base"} };
}

# 覚えてある JSON（{ 名前 → 中身 }）。変えるときは change_json で、$act に渡して書き換える。ほかの呼び出しと同時でも、失われない
sub read_json { my ($name) = @_; return eval { $JSON->decode(slurp("$DATA/$name.json") // '{}') } // {} }
sub change_json {
  my ($name, $act) = @_;
  open my $turn, '>', "$DATA/.$name" or die "$DATA: $!\n";
  flock $turn, LOCK_EX;
  my $all = read_json($name);
  $act->($all);
  put("$DATA/$name.json", $JSON->encode($all));
}

# タスクにつながっている PR と Issue。{ タスクの番号 → [{ view, host, repo, number, title, branch, off }] }。
# branch は、PR をつないだときのブランチ（そこにいる間は、サイドパネルに出す PR になる）。off は、外した PR（ブランチから見つかっても、出さない）
sub links { return read_json('links') }
sub change_links {
  my ($act) = @_;
  change_json(links => sub {
    my ($links) = @_;
    # もう無いタスクのものは、残さない
    my %there = map { $$_{id} => 1 } @{ app_json('task', 'list') };
    delete $$links{$_} for grep { !$there{$_} } keys %$links;
    $act->($links);
  });
}

# 端末やエージェントに見せる 1 行の、1 つの欄。ほかの人が書いた題などから、制御文字と見えない文字を除く
sub plain { return ($_[0] // '') =~ s/[\x{ad}\x{61c}\x{200b}\x{200c}\x{200e}\x{200f}\x{202a}-\x{202e}\x{2060}-\x{206f}\x{feff}\x{e0000}-\x{e007f}]//gr =~ s/[\x00-\x1f\x7f-\x9f\x{2028}\x{2029}]+/ /gr }

# 同じ PR か Issue か
sub same_link { my ($one, $other) = @_; return $$one{host} eq $$other{host} && lc $$one{repo} eq lc $$other{repo} && $$one{number} == $$other{number} }

# 番号（今いるリポジトリのもの）か URL が指す所。{ host, repo, number }。形が違えば undef
sub named {
  my ($word) = @_;
  return { host => lc $1, repo => $2, number => $3 + 0 } if $word =~ m{^https://([^/]+)/([\w.-]+/[\w.-]+)/(?:pull|issues)/(\d+)(?:[/?\#].*)?$};
  my ($number) = $word =~ /^#?(\d+)$/ or return undef;
  my $here = here();
  return { host => $$here{host}, repo => $$here{repo}, number => $number + 0 };
}

# それが、PR か Issue か。named に { view, title, url, state, branch } を足す。branch は PR のブランチで、フォークからのものには無い
sub about {
  my $named = named(@_) or return undef;
  my ($owner, $name) = split /\//, $$named{repo};
  my ($said) = graphql($$named{host}, 'about', { owner => $owner, name => $name, number => $$named{number} });
  my $one = $JSON->decode($said)->{data}{repository}{issueOrPullRequest};
  my $pull = $$one{__typename} eq 'PullRequest';
  return { %$named, view => $pull ? 'pull' : 'issue', title => $$one{title}, url => $$one{url}, state => $$one{state}, branch => $pull && !$$one{isCrossRepository} ? $$one{headRefName} : undef };
}

# 今いるブランチの、PR の下書きの名前。kept の中の draft-<これ>（利用者が書いているもの）と handed-<これ>（エージェントが渡したもの）
sub draft_name { my ($here) = @_; return md5_hex(encode_utf8("$$here{host}/$$here{from} $$here{head}")) }

# 送ってよいホストか。GitHub でない所に送ると、環境変数にある企業向けのトークンが、そこに渡ってしまう
sub known_host {
  my ($host) = @_;
  return 1 if $host eq 'github.com' || $host =~ /\.ghe\.com$/ || $host eq lc env('GH_HOST');
  # サインインしてあるホスト。環境変数のトークンは、どのホストにも使えることになるので、除いて聞く
  my $known = "$DATA/hosts-" . md5_hex(encode_utf8(env('PLUGIN_CONFIG_DIR')));
  if (!fresh($known, 600)) {
    my ($code, $out) = run([gh_path(), 'auth', 'status', '--json', 'hosts'], env => { %{ account() }, map { $_ => '' } qw(GH_ENTERPRISE_TOKEN GITHUB_ENTERPRISE_TOKEN) });
    my $said = $code ? {} : eval { $JSON->decode($out) } // {};
    put($known, encode_utf8(join "\n", keys %{ $$said{hosts} // {} }));
  }
  return grep { lc eq $host } split /\n/, decode_utf8(slurp($known));
}

# 上限に当たったので、それまで聞かない時刻を覚えるファイル。REST と GraphQL は、別に数えられる
sub pause_of { my ($host, $kind) = @_; return "$DATA/pause-$kind-$host" }

# gh api で聞き、返事の中身（バイト）と、ヘッダー（小文字の名前）を返す。
# partial は、欠かせない項目（data の中の道）。それがあれば、一部だけ取れなかった返事（見る権限の無い所からの言及など）も受け取る
sub api {
  my ($host, $args, %how) = @_;
  # URL で渡されたものなど。知らないホストに、環境変数のトークンを送らないように
  problem('host', host => $host) unless known_host($host);
  my $pause = pause_of($host, $$args[0] eq 'graphql' ? 'graphql' : 'rest');
  my $until = slurp($pause) // 0;
  problem('limited', until => $until + 0) if $until > time;
  my ($code, $out, $err) = run([gh_path(), 'api', '--include', '--hostname', $host, @$args], input => $how{input}, limit => $how{limit}, env => account());
  $err = decode_utf8($err) =~ s/\s+\z//r;
  # 新しい gh は、色の付いたログを、言わないと返さない。古い gh には、この指定が無い
  if ($code && $err =~ /--allow-escape-sequences/ && !$how{colored}) {
    return api($host, ['--allow-escape-sequences', @$args], %how, colored => 1);
  }
  problem('signin', host => $host) if $code == 4 || $err =~ /gh auth login/;
  my ($head, $body) = $out =~ /\A(HTTP\/.*?\r?\n)\r?\n(.*)\z/s;
  problem($err =~ /unknown (?:flag|command)/ ? 'old' : $err =~ /connect|dial|lookup|network|timeout|tls/i || $err eq '' ? 'offline' : 'failed', detail => $err) unless defined $head;
  my ($status) = $head =~ /^HTTP\S* (\d+)/;
  my %header = map { /^([^:\s]+):\s*(.*?)\r?$/ ? (lc $1 => $2) : () } split /\n/, $head;
  return ($body, \%header) if !$code;

  my $said = eval { $JSON->decode($body) } // {};
  my @errors = ref $$said{errors} eq 'ARRAY' ? grep { ref } @{ $$said{errors} } : ();
  my $type = join ' ', map { $$_{type} // '' } @errors;
  my $detail = join("\n", map { $$_{message} // () } @errors) || $$said{message} || $err;
  my $spent = ($header{'x-ratelimit-remaining'} // '') eq '0';
  if ($status == 429 || $type =~ /RATE_LIMIT/ || ($status == 403 && ($spent || $header{'retry-after'} || $detail =~ /rate limit/i))) {
    my $at = $header{'retry-after'} ? time + $header{'retry-after'} : $spent ? $header{'x-ratelimit-reset'} : time + 60;
    put($pause, $at);
    problem('limited', until => $at + 0);
  }
  problem('expired', host => $host) if $status == 401;
  if ($how{partial}) {
    my $found = $$said{data};
    $found = ref $found eq 'HASH' ? $$found{$_} : undef for @{ $how{partial} };
    return ($body, \%header) if defined $found;
  }
  problem('sso', detail => $detail, url => $1) if ($header{'x-github-sso'} // '') =~ /url=(\S+)/;
  problem('scopes', host => $host, detail => $detail) if $type =~ /INSUFFICIENT_SCOPES/;
  # 混み合っているか、答えを作るのに時間がかかりすぎた
  problem('busy', status => $status, until => time + 60) if $status >= 500;
  problem('gone', detail => $detail) if $status == 404 || $type =~ /NOT_FOUND/;
  problem('failed', detail => $detail);
}

# GraphQL で聞く。queries のファイルの名前（いくつでも。部品のファイルも）と、変数
sub graphql {
  my ($host, $files, $variables, %how) = @_;
  my $query = join "\n", map { ref ? $$_ : decode_utf8(slurp("$HERE/queries/$_.graphql")) } ref $files ? @$files : $files;
  return api($host, ['graphql', '--input', '-'], input => $JSON->encode({ query => $query, variables => $variables }), %how);
}

# 時刻。今日でなければ、日付も付ける
sub clock {
  my ($at) = @_;
  my (undef, $min, $hour, $day, $month, $year) = localtime $at;
  my @now = localtime;
  my $time = sprintf '%d:%02d', $hour, $min;
  return "$day $month $year" eq "@now[3, 4, 5]" ? $time : sprintf '%d/%d %s', $month + 1, $day, $time;
}

# 2031-01-03T00:05:00Z を、1970 年からの秒に
sub when {
  my ($y, $m, $d, $H, $M, $S) = ($_[0] // '') =~ /^(\d+)-(\d+)-(\d+)T(\d+):(\d+):(\d+)/ or return undef;
  return timegm($S, $M, $H, $d, $m - 1, $y);
}

1;
