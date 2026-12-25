# 会話の記録から、使ったトークンの数を取り出して、数える。取り出すのは、数・モデル・時刻・フォルダだけで、会話の内容は取り出さない。
# 数えたものは tokens.db に持つ（SQLite は、macOS の Perl に入っている）。2 回目からは、増えた分だけを読む
use strict;
use warnings;
use utf8;
use Cwd 'abs_path';
use DBI;
use Encode qw(decode_utf8 encode_utf8);
use Fcntl qw(:flock SEEK_SET);
use File::Find 'find';
use JSON::PP 'decode_json';
use POSIX ();
use Time::Local 'timelocal';

my $data = $ENV{TASK_PLUGIN_DATA};
my $db;
# 残しておく日数。元の記録が消えても（Claude Code は 30 日で消す）、その間は見られる
my $KEEP = 92;
# これより多く読むなら、裏で読む（バイト）。1 秒に 500 MB ほど読める
my $MUCH = $ENV{USAGE_MUCH} // 200_000_000;

sub database {
  return $db if $db;
  $db = DBI->connect("dbi:SQLite:dbname=$data/tokens.db", '', '', { RaiseError => 1, PrintError => 0, sqlite_unicode => 1 });
  $db->sqlite_busy_timeout(10_000);
  # wal への切り替えは、ほかが開いていると、待たずに失敗する（サイドバーの行とページが、同時に初めて開くとき）
  open my $lock, '>>', "$data/tokens.opening" or die "$data/tokens.opening: $!\n";
  flock $lock, LOCK_EX;
  # 数えている間も、集計を読めるように
  $db->do('pragma journal_mode = wal');
  # talk は会話の番号。Claude Code のサブエージェントの記録は、別のファイルでも同じ会話
  $db->do('create table if not exists files (id integer primary key, path text unique, service text, account text, project text, talk text, started int, read int not null default 0, state text)');
  $db->do('create table if not exists models (id integer primary key, name text unique)');
  # 1 行が、返事 1 つ。at は時刻（1970 年からの時間）、long は長い入力の割り増し、factor は速いモードなどの倍率。written_long は、1 時間のキャッシュ
  $db->do('create table if not exists used (id text primary key, at int, file int, model int, long int, factor real, input int, output int, read int, written int, written_long int) without rowid');
  $db->do('create index if not exists used_at on used (at)');
  return $db;
}

my $PRICES = decode_json(slurp('prices.json'));
# 値段を確かめた日
sub prices_checked { return $$PRICES{checked} }

# 値段の表にある名前。日付（-20251101・-2025-11-01）や、[1m]、クラウドの前後の飾りを除く
sub plain {
  return $_[0] =~ s/^.*(?=claude-)//r =~ s/\[.*\]\z//r =~ s/[@-]v?\d+:\d+\z//r =~ s/[@-](?:\d{8}|\d{4}-\d\d-\d\d)\z//r;
}

# 時刻は、書いてある秒まで見る
sub hour { return int((when($_[0]) // return undef) / 3600) }

sub numbers { my %found; $found{$1} //= $2 while $_[0] =~ /"(\w+)":(\d+)/g; return %found }

# 記録の行から、返事 1 つ分を取り出す。使用量の無い行なら、何も返さない。$state は、続きを読むために覚えておくもの
my %READ = (
  # 1 つの返事が何行にも分かれ、どの行にも、そこまでの使用量が書いてある
  claude => sub {
    my ($line, $state) = @_;
    $$state{folder} = decode_utf8($1) if !defined $$state{folder} && $line =~ /"cwd":("(?:[^"\\]|\\.)*")/;
    $$state{talk} = $1 if !defined $$state{talk} && $line =~ /"sessionId":"([^"\\]+)"/;
    my $at = rindex $line, '"usage":{';
    my $from = index $line, '"message":{';
    return if $at < 0 || $from < 0 || index($line, '"role":"assistant"') < 0;
    my $head = substr $line, $from, 400;
    my $usage = substr $line, $at, 900;
    my ($model) = $head =~ /"model":"([^"\\]+)"/ or return;
    my ($id) = $head =~ /"id":"([^"\\]+)"/;
    ($id) = $line =~ /"uuid":"([^"\\]+)"/ unless $id;
    my $hour = hour(substr($line, rindex($line, '"timestamp":"') + 13, 40) =~ s/".*//sr) // return;
    my %n = numbers($usage);
    my $long = $n{ephemeral_1h_input_tokens} // 0;
    my $written = $n{cache_creation_input_tokens} // 0;
    $long = $written if $long > $written;
    my $factor = (index($usage, '"speed":"fast"') < 0 ? 1 : 2) * (index($usage, '"inference_geo":"us"') < 0 ? 1 : 1.1);
    return [$id, $hour, decode_utf8($model), $factor, $n{input_tokens} // 0, $n{output_tokens} // 0, $n{cache_read_input_tokens} // 0, $written - $long, $long];
  },
  # 会話の合計が、少しずつ増えて何度も書かれる。同じ合計が、続けて書かれることもある
  codex => sub {
    my ($line, $state) = @_;
    if (index($line, '"payload":{"type":"token_count"') >= 0) {
      my ($text) = $line =~ /"total_token_usage":\{([^{}]*)\}/ or return;
      my %total = numbers($text);
      my @total = map { $_ // 0 } @total{qw(input_tokens cached_input_tokens output_tokens)};
      my @before = @{ $$state{total} // [0, 0, 0] };
      return if "@total" eq "@before";
      $$state{total} = \@total;
      my %last = $line =~ /"last_token_usage":\{([^{}]*)\}/ ? numbers("$1") : ();
      my ($input, $cached, $output) = %last ? map { $_ // 0 } @last{qw(input_tokens cached_input_tokens output_tokens)} : map { $total[$_] < $before[$_] ? $total[$_] : $total[$_] - $before[$_] } 0 .. 2;
      my $hour = hour($line =~ /^\{"timestamp":"([^"]*)"/ ? $1 : '') // return;
      # 分岐した会話には、元の会話が写される。やり取りの番号と合計は、そのまま
      return [join(':', $$state{turn} // $$state{talk} // '', @total), $hour, $$state{model} // 'unknown', 1, $input - $cached, $output, $cached, 0, 0];
    }
    if (index($line, '"type":"turn_context"') >= 0) {
      $$state{model} = decode_utf8($1) if $line =~ /"model":"([^"\\]+)"/;
      $$state{turn} = $1 if $line =~ /"turn_id":"([^"\\]+)"/;
    } elsif (index($line, '"type":"session_meta"') >= 0) {
      $$state{talk} //= $1 if $line =~ /"id":"([^"\\]+)"/;
      $$state{folder} //= decode_utf8($1) if $line =~ /"cwd":("(?:[^"\\]|\\.)*")/;
    }
    return;
  },
);

# 動かしたフォルダの、元のプロジェクト。git の worktree なら、元のリポジトリ。消えた worktree は、置き場所の名前から
sub project_of {
  my ($folder) = @_;
  for (my $at = $folder; $at =~ /\/./; $at =~ s/\/[^\/]*\z//) {
    my $git = encode_utf8("$at/.git");
    return $at if -d $git;
    return decode_utf8($1) if -f $git && (slurp($git) // '') =~ /^gitdir: (.+)\/\.git\/worktrees\//;
  }
  return $folder =~ s/\/\.claude\/worktrees\/.*//r =~ s/\.worktrees\/.*//r;
}

# 読む記録。[パス, サービス, アカウント, 大きさ]
sub logs {
  my @found;
  my $since = time - $KEEP * 86_400;
  for my $service (services()) {
    my ($usual, @places) = $service eq 'claude' ? ('~/.claude', 'projects') : ('~/.codex', 'sessions', 'archived_sessions');
    my %seen;
    # 指定なしで使っていた分も。同じ場所を登録してあれば、登録した名前のほうで数える
    for my $account ((map { $$_[1] } registered($service)), setting($service, 'config_dir'), '') {
      my $home = encode_utf8(expand($account eq '' ? $usual : $account));
      # 外付けのディスクなどへのリンクは、行き先を読む
      my @roots = grep { !$seen{$_}++ } map { abs_path($_) } grep { -d } map { "$home/$_" } @places;
      find({ no_chdir => 1, wanted => sub {
        return unless /\.jsonl\z/;
        my (undef, undef, undef, undef, undef, undef, undef, $size, undef, $changed) = stat or return;
        push @found, [decode_utf8($_), $service, $account, $size, $changed] if $changed > $since;
      } }, @roots) if @roots;
    }
  }
  # 新しい記録から。数え終わる前でも、近い日の分は見られる
  return sort { $$b[4] <=> $$a[4] } @found;
}

# 前に読んだ所から、増えた分だけを読む
sub count_file {
  my ($log, $told) = @_;
  my ($path, $service, $account, $size) = @$log;
  my $known = $db->selectrow_hashref('select * from files where path = ?', undef, $path);
  if (!$known) {
    $db->do('insert into files (path, service, account) values (?, ?, ?)', undef, $path, $service, $account);
    $known = { id => $db->sqlite_last_insert_rowid, read => 0 };
  }
  # 短くなっていたら、書き直されている。初めから読む（同じ返事は、数え直されない）
  my $from = $$known{read} > $size ? 0 : $$known{read};
  my $state = $from && $$known{state} ? decode_json(encode_utf8($$known{state})) : {};
  open my $in, '<:raw', encode_utf8($path) or return;
  seek $in, $from, SEEK_SET;
  my $add = $db->prepare_cached('insert into used values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) on conflict (id) do update set file = case when excluded.at <= at then excluded.file else file end, at = min(at, excluded.at), output = max(output, excluded.output), input = max(input, excluded.input), read = max(read, excluded.read), written = max(written, excluded.written), written_long = max(written_long, excluded.written_long)');
  my $first;
  while (my $line = <$in>) {
    # 書いている途中の行は、次に読む
    last unless substr($line, -1) eq "\n";
    $from += length $line;
    $told->(length $line);
    my $one = $READ{$service}->($line, $state) or next;
    my ($id, $hour, $name, $factor, $input, $output, $read, $written, $long) = @$one;
    next unless $input + $output + $read + $written + $long;
    $first //= $hour;
    my $over = $PRICES->{long}{ plain($name) };
    my $is_long = $over && $input + $read + $written + $long > $$over{over} ? 1 : 0;
    $add->execute($id, $hour, $$known{id}, model_id($name), $is_long, $factor, $input, $output, $read, $written, $long);
  }
  my $project = $$known{project} // ($$state{folder} ? project_of(JSON::PP->new->allow_nonref->decode($$state{folder})) : undef);
  $db->do('update files set read = ?, state = ?, project = ?, talk = ?, started = coalesce(started, ?) where id = ?', undef, $from, JSON::PP->new->canonical->encode($state), $project, $$state{talk}, $first, $$known{id});
}

my %models;
sub model_id {
  my ($name) = @_;
  return $models{$name} //= do {
    $db->do('insert or ignore into models (name) values (?)', undef, $name);
    $db->selectrow_array('select id from models where name = ?', undef, $name);
  };
}

# 増えた分を数える。すぐ済まなければ、裏で数えて、{ done, total }（バイト）を返す。済んでいれば undef
my $PATIENCE = 5;
sub count {
  database();
  open my $lock, '>>', "$data/tokens.lock" or die "$data/tokens.lock: $!\n";
  my $progress = "$data/tokens.progress";
  my $until = time + $PATIENCE;
  until (flock $lock, LOCK_EX | LOCK_NB) {
    # 裏で数えているなら、待っても終わらない
    return decode_json(slurp($progress) // '{"done":0,"total":1}') if -e $progress || time >= $until;
    select undef, undef, undef, 0.1;
  }
  my %read = map { @$_ } @{ $db->selectall_arrayref('select path, read from files') };
  my @logs = grep { ($read{ $$_[0] } // 0) != $$_[3] } logs();
  my $total = 0;
  $total += $$_[3] - ($read{ $$_[0] } // 0) for @logs;
  if ($total > $MUCH) {
    put($progress, "{\"done\":0,\"total\":$total}");
    # 分けたプロセスには、DB のつながりを持ち込めない
    $db->disconnect;
    undef $db;
    my $child = fork // die "fork: $!\n";
    return { done => 0, total => $total } if $child;
    # 呼んだ側は、出力が閉じるまで待っている
    POSIX::setsid();
    open STDIN, '<', '/dev/null';
    open STDOUT, '>', '/dev/null';
    open STDERR, '>', '/dev/null';
    POSIX::nice(10);
    database();
  }
  my ($done, $said, $kept) = (0, time, time);
  $db->begin_work;
  for my $log (@logs) {
    my $told = sub {
      $done += $_[0];
      return if $total <= $MUCH || time == $said;
      $said = time;
      put($progress, "{\"done\":$done,\"total\":$total}");
    };
    # 1 つの記録がおかしくても、ほかは数える。同じ所で止まり続けないように、そこまでは読んだことにする
    if (!eval { count_file($log, $told); 1 }) {
      die $@ if $@ =~ /DBD|DBI/;
      warn "$$log[0]: $@";
      $db->do('update files set read = ?, state = null where path = ?', undef, $$log[3], $$log[0]);
    }
    next if time - $kept < 2;
    # 途中で止まっても、読んだ分は残る
    $db->commit;
    $db->begin_work;
    $kept = time;
  }
  $db->do('delete from used where at < ?', undef, int(time / 3600) - $KEEP * 24);
  $db->commit;
  unlink $progress;
  POSIX::_exit(0) if $total > $MUCH;
  return undef;
}

# 今日使った分。{ cost, tokens }。4 分に 1 回だけ数える。初めて数えている間は undef
sub today {
  my $saved = "$data/today.json";
  my ($day, $month, $year) = (localtime)[3, 4, 5];
  my $known = decode_json(slurp($saved) // '{}');
  $known = undef if ($$known{day} // '') ne "$year/$month/$day";
  # 数えられない間は、少し前のものを出す
  return $known if $known && recent($saved, 4) || count();
  my $since = int(timelocal(0, 0, 0, $day, $month, $year) / 3600);
  my %wanted = map { $_ => 1 } services();
  my $rows = database()->selectall_arrayref(
    'select f.service, m.name, u.long, u.factor, sum(u.input), sum(u.output), sum(u.read), sum(u.written), sum(u.written_long)
    from used u join files f on f.id = u.file join models m on m.id = u.model where u.at >= ? group by f.service, u.model, u.long, u.factor', undef, $since);
  my ($cost, $tokens) = (0, 0);
  for (grep { $wanted{ $$_[0] } } @$rows) {
    my (undef, @used) = @$_;
    $cost += price(@used) // 0;
    $tokens += $used[$_] for 3 .. $#used;
  }
  my $found = { day => "$year/$month/$day", cost => $cost, tokens => $tokens };
  put($saved, JSON::PP->new->encode($found));
  return $found;
}

# 使った分の値段（ドル）。表に無いモデルなら undef
sub price {
  my ($model, $long, $factor, @tokens) = @_;
  my $name = plain($model);
  my $prices = $long && $PRICES->{long}{$name} ? $PRICES->{long}{$name}{prices} : $PRICES->{models}{$name} or return undef;
  my $sum = 0;
  # 表の並びは、入力・出力・キャッシュの読み・書き（5 分）・書き（1 時間）。キャッシュの書きの値段が無ければ、入力と同じ
  $sum += $tokens[$_] * ($$prices[$_] // $$prices[0]) for 0 .. $#tokens;
  return $sum * $factor / 1_000_000;
}

1;
