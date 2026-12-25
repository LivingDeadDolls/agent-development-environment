# PR の様子を見て、前に見たときから何が変わったかを調べる。wait.pl（終わるまで待つ）と watch.pl（見張る）が読み込む
use strict;
use warnings;
use utf8;
use Fcntl qw(LOCK_EX LOCK_NB);
use FindBin '$Bin';
use POSIX ();
our ($DATA, $JSON);

# 引用の長さの上限（文字）。1 つの分と、全部の分
my ($MOST, $ALL) = (4000, 40_000);
# 書き込みを許されている人。ほかの人の文は、エージェントに自動では渡さない（公開のリポジトリでは、だれでも書ける）
my $TRUSTED = qr/^(?:OWNER|MEMBER|COLLABORATOR)$/;

# 落ちたか・動いているか・通ったか。知らない結果は、見落とさないように、落ちたもの。page/pull.js の checkOf と同じ
sub state_of {
  my ($one) = @_;
  return { SUCCESS => 'passed', PENDING => 'running', EXPECTED => 'running' }->{ $$one{state} } // 'failed' if $$one{__typename} eq 'StatusContext';
  return 'running' if $$one{status} ne 'COMPLETED';
  return { SUCCESS => 'passed', NEUTRAL => 'skipped', SKIPPED => 'skipped', STALE => 'skipped' }->{ $$one{conclusion} // '' } // 'failed';
}

# 今の様子。{ title, url, state, head, running, passed, conflict（分からなければ undef）, failed: [{ name, url }], talks: [{ id, who, at, verdict, texts, known }] }。texts は、本文と、行へのコメント 1 つずつ
sub look {
  my ($one) = @_;
  my ($owner, $name) = split /\//, $$one{repo};
  my ($said) = graphql($$one{host}, 'watch', { owner => $owner, name => $name, number => $$one{number} + 0 }, partial => ['repository', 'pullRequest']);
  my $pull = $JSON->decode($said)->{data}{repository}{pullRequest};
  my %latest;
  for my $check (@{ (($$pull{statusCheckRollup} // {})->{contexts} // {})->{nodes} // [] }) {
    my $suite = $$check{checkSuite} // {};
    my $run = $$suite{workflowRun} // {};
    my $group = ($$run{workflow} // {})->{name} // ($$suite{app} // {})->{name};
    my $key = join ' / ', grep { defined } $group, $$check{name} // $$check{context};
    my $row = { name => $key, state => state_of($check), at => $$check{startedAt} // $$check{createdAt} // '', url => $$check{detailsUrl} // $$check{targetUrl} };
    # 同じ出来事で動かし直したものは、新しいほうだけ
    my $before = $latest{ $key . "\n" . ($$run{event} // '') };
    $latest{ $key . "\n" . ($$run{event} // '') } = $row if !$before || $$row{at} ge $$before{at};
  }
  my %count;
  $count{ $$_{state} }++ for values %latest;
  # 自分か、書き込みを許された人の PR なら、ボットの指摘も、その人のコードへのもの
  my $own = $$pull{viewerDidAuthor} || ($$pull{authorAssociation} // '') =~ $TRUSTED;
  my @talks;
  for my $talk (@{ $$pull{comments}{nodes} }, @{ $$pull{reviews}{nodes} }) {
    my $bot = (($$talk{author} // {})->{__typename} // '') eq 'Bot';
    my $review = $$talk{state};
    # 自分（とエージェント）が書いたもの、まだ出していないもの、ボットの報告（カバレッジなど）は、知らせない
    next if $$talk{viewerDidAuthor} || ($review // '') eq 'PENDING' || ($bot && !defined $review);
    my @lines = map { $$_{path} . (defined($$_{line} // $$_{originalLine}) ? ':' . ($$_{line} // $$_{originalLine}) : '') . "\n$$_{body}" } @{ ($$talk{comments} // {})->{nodes} // [] };
    push @talks, {
      id => $$talk{id},
      who => ($$talk{author} // {})->{login} // t('nobody'),
      at => $$talk{submittedAt} // $$talk{createdAt} // '',
      verdict => { APPROVED => 'approved', CHANGES_REQUESTED => 'changes' }->{ $review // '' } // 'said',
      texts => [grep { /\S/ } $$talk{body}, @lines],
      known => ($$talk{authorAssociation} // '') =~ $TRUSTED || ($bot && $own) ? 1 : 0,
    };
  }
  return {
    (map { $_ => $$pull{$_} } qw(title url state)),
    head => $$pull{headRefOid},
    running => $count{running} // 0,
    passed => $count{passed} && !$count{running} && !$count{failed} ? 1 : 0,
    failed => [sort { $$a{name} cmp $$b{name} } grep { $$_{state} eq 'failed' } values %latest],
    conflict => { CONFLICTING => 1, MERGEABLE => 0 }->{ $$pull{mergeable} // '' },
    talks => \@talks,
  };
}

# 覚えておくもの。次に見たときに、比べる
sub seen_of {
  my ($now, $before) = @_;
  return { state => $$now{state}, head => $$now{head}, passed => $$now{passed}, conflict => $$now{conflict} // ($before // {})->{conflict} // 0, failed => [map { $$_{name} } @{ $$now{failed} }], talks => [map { $$_{id} } @{ $$now{talks} }], last => (sort map { $$_{at} } @{ $$now{talks} })[-1] // ($before // {})->{last} // '' };
}

# 前に見たとき（seen_of）から、変わったこと。[種類, …]。merged と closed は、そこで終わり
sub news {
  my ($before, $now) = @_;
  return ([lc $$now{state}]) if $$now{state} ne 'OPEN' && $$before{state} eq 'OPEN';
  my $same = $$before{head} eq $$now{head};
  my %old = map { $_ => 1 } $same ? @{ $$before{failed} } : ();
  my %read = map { $_ => 1 } @{ $$before{talks} };
  my @failed = grep { !$old{ $$_{name} } } @{ $$now{failed} };
  # 見るのは終わりの 20 件なので、1 つ消えると、その前の古いものが入ってくる
  my @talks = grep { !$read{ $$_{id} } && $$_{at} ge ($$before{last} // '') } @{ $$now{talks} };
  return (
    @failed ? ['failed', @failed] : (),
    $$now{passed} && !($same && $$before{passed}) ? ['passed'] : (),
    $$now{conflict} && !$$before{conflict} ? ['conflict'] : (),
    @talks ? ['talks', @talks] : (),
  );
}

# 各行の頭に「> 」を付ける。page/hand.js の quoted と同じ
sub quoted {
  my ($text) = @_;
  $text =~ s/[\x{ad}\x{61c}\x{200b}\x{200c}\x{200e}\x{200f}\x{202a}-\x{202e}\x{2060}-\x{206f}\x{feff}\x{e0000}-\x{e007f}\r]//g;
  $text =~ s/[\x00-\x08\x0b-\x1f\x7f-\x9f]/ /g;
  $text =~ s/\A\s+|\s+\z//g;
  $text = substr($text, 0, $MOST) . "\n…" if length $text > $MOST;
  return join "\n", map { "> $_" =~ s/\s+\z//r } split /[\n\x{2028}\x{2029}]/, $text;
}

# 変わったことを、エージェントが読む文にする。ほかの人が書いたもの（チェックの名前も）は、どれも引用にする
sub tell_of {
  my ($one, $now, @news) = @_;
  my (@lines, @quotes);
  for (@news) {
    my ($kind, @some) = @$_;
    if ($kind eq 'failed') {
      push @lines, t('watch-failed', count => scalar @some);
      push @quotes, join "\n", map { join ' ', grep { defined } @$_{qw(name url)} } @some;
    } elsif ($kind eq 'talks') {
      for (grep { $$_{known} } @some) {
        push @lines, t("watch-$$_{verdict}", who => $$_{who});
        my $who = $$_{who};
        push @quotes, map { "$who:\n$_" } @{ $$_{texts} };
      }
      my $others = grep { !$$_{known} } @some;
      push @lines, t('watch-others', count => $others) if $others;
    } else {
      push @lines, t("watch-$kind");
    }
  }
  my ($left, @shown) = ($ALL);
  for (@quotes) {
    my $one = quoted($_);
    last if ($left -= length $one) < 0;
    push @shown, $one;
  }
  my $more = @quotes - @shown;
  return join("\n\n", t('about-pull', number => $$one{number}) . ": $$now{url}", join("\n", map { "- $_" } @lines), @shown ? (t('ask-quoted'), @shown) : (), $more ? t('watch-more', count => $more) : ()) . "\n";
}

# 「タスク ホスト/持ち主/名前#番号」。見張っているもの（watch.json）と、待った後に見たもの（waited.json）の名前
sub watch_name { my ($task, $one) = @_; return lc "$task $$one{host}/$$one{repo}#$$one{number}" }
# 見張っているもの。{ 名前 → { task, tab, account, host, repo, number, seen, quiet, lost, held } }
sub watches { return read_json('watch') }

# 見張るものがあれば、裏で動かす。もう動いていれば、何もしない。アプリを開き直した後も、サイドパネルやカードを出すときに、ここから続きが始まる
sub keep_watching {
  return unless %{ watches() };
  open my $turn, '>>', "$DATA/.watching" or return;
  flock $turn, LOCK_EX | LOCK_NB or return;
  close $turn;
  my $child = fork // return;
  return waitpid $child, 0 if $child;
  # 呼んだスクリプトとアプリから離す。出力をつないだままだと、呼び出しが終わらない
  POSIX::setsid();
  my $again = fork;
  POSIX::_exit(0) if $again || !defined $again;
  chdir '/';
  open STDIN, '<', '/dev/null';
  open STDOUT, '>', '/dev/null';
  open STDERR, '>', "$DATA/watch.log";
  { no warnings 'exec'; exec "$Bin/watch.pl", '--loop', @_ }
  POSIX::_exit(1);
}

1;
