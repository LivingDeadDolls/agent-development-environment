#!/usr/bin/perl
# サイドバーのタスクのカードに出す札（PR の状態とチェックの結果）。1 行に 1 つ「タスクの番号<タブ>文字<タブ>説明<タブ>色<タブ>URL」。
# 出すのは、自分の worktree で作業しているタスクの、今のブランチの PR と、つないだ PR。全部のタスクの分を、ホストとアカウントごとに 1 回で聞く。
# 聞けなければ、前に出したものを、そのまま出す
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
use JSON::PP ();
require "$Bin/common.pl";
our ($DATA, $JSON);

# 1 回に聞く数
my $MOST = 40;

# そのフォルダの、今のブランチ。1 分ごとに全部のタスクを見るので、git を動かさずに、ファイルから読む。分からなければ undef
sub branch_of {
  my ($folder) = @_;
  my $place = encode_utf8($folder) . '/.git';
  if (-f $place) {
    ($place) = (slurp($place) // '') =~ /^gitdir: (.+)$/m or return undef;
    $place = encode_utf8($folder) . "/$place" unless $place =~ m{^/};
  }
  my ($branch) = (slurp("$place/HEAD") // '') =~ m{^ref: refs/heads/(.+)$} or return undef;
  return decode_utf8($branch);
}

# { 名前 → 値 } を、使える間だけ覚えておく
sub remembered {
  my ($known, $key, $seconds, $ask) = @_;
  my $found = $$known{$key};
  if (!$found || $$found{at} < time - $seconds) { $$known{$key} = $found = { at => time, value => scalar $ask->() } }
  return $$found{value};
}

# 自分の worktree の、今のブランチの PR を探す所。{ host, repo, number か（branch, owner） }。分からなければ undef
sub place_of {
  my ($known, $folder) = @_;
  my $branch = branch_of($folder) // return undef;
  # どこへの PR かは、リモートの設定で決まる。ブランチが変わらなければ、あまり変わらない
  return remembered($known, "$folder\n$branch", 600, sub {
    chdir encode_utf8($folder) or return undef;
    my $here = eval { here() } or return undef;
    my ($owner) = split /\//, $$here{from};
    return { host => $$here{host}, repo => $$here{repo}, $$here{pull} ? (number => $$here{pull}) : (branch => $$here{head}, owner => $owner) };
  });
}

# 出すもの。[{ task, account, host, repo, number か（branch, owner）, off: 外した番号, beside: ほかにつないだ PR があるか }]
sub wanted {
  my $links = links();
  my %account;
  my $known = read_json('cards-places');
  my @wanted;
  for my $task (@{ app_json('task', 'list') }) {
    next if ($$task{place} // '') eq 'archived';
    my @linked = @{ $$links{ $$task{id} } // [] };
    my @pulls = grep { $$_{view} eq 'pull' && !$$_{off} } @linked;
    my $folder = $$task{folder} // '';
    next if !@pulls && $folder eq '';
    # アカウントは、プロジェクトごとの設定
    my $account = $account{ $$task{project} } //= remembered($known, "account $$task{project}", 600, sub {
      my ($row) = grep { $$_{key} eq 'plugins.github.config_dir' } @{ app_json('config', 'list', '--project', $$task{project}) };
      return ($row // {})->{value} // '';
    });
    # 知っているホストは、アカウントごとに違う
    local $ENV{PLUGIN_CONFIG_DIR} = encode_utf8($account);
    my @off = map { $$_{number} } grep { $$_{off} } @linked;
    my $here = $folder ne '' && place_of($known, $folder);
    push @wanted, { task => $$task{id}, account => $account, %$here, off => \@off, beside => scalar @pulls } if $here;
    # いくつもつないであれば、初めの 3 つ
    push @wanted, map { { task => $$task{id}, account => $account, host => $$_{host}, repo => $$_{repo}, number => $$_{number} } } @pulls[0 .. ($#pulls > 2 ? 2 : $#pulls)];
  }
  delete $$known{$_} for grep { $$known{$_}{at} < time - 86400 } keys %$known;
  put("$DATA/cards-places.json", $JSON->encode($known));
  return @wanted;
}

# 同じホストとアカウントのものを、1 回で聞く。それぞれの PR を入れて返す
sub ask {
  my ($host, @some) = @_;
  my (@types, @parts, %values);
  for my $i (0 .. $#some) {
    my $one = $some[$i];
    @values{ "o$i", "n$i" } = split /\//, $$one{repo};
    push @types, "\$o$i: String!", "\$n$i: String!";
    if (defined $$one{number}) {
      push @types, "\$p$i: Int!";
      $values{"p$i"} = $$one{number} + 0;
      push @parts, "a$i: repository(owner: \$o$i, name: \$n$i) { pullRequest(number: \$p$i) { ...Card } }";
    } else {
      push @types, "\$b$i: String!";
      $values{"b$i"} = $$one{branch};
      push @parts, "a$i: repository(owner: \$o$i, name: \$n$i) { defaultBranchRef { name } pullRequests(headRefName: \$b$i, first: 5, orderBy: { field: CREATED_AT, direction: DESC }) { nodes { ...Card } } }";
    }
  }
  my $query = 'query (' . join(', ', @types) . ") {\n" . join("\n", @parts) . "\n}";
  my ($said) = graphql($host, [\$query, 'part-card'], \%values, partial => []);
  my $data = $JSON->decode($said)->{data};
  for my $i (0 .. $#some) {
    my $found = $$data{"a$i"} // next;
    my $one = $some[$i];
    my %off = map { $_ => 1 } @{ $$one{off} // [] };
    # 同じ名前のブランチは使い回される。ほかの人のフォークのものは除き、開いているもの、無ければ新しいもの（page/pull.js の pullOf と同じ）
    my @some = $$found{pullRequest} ? $$found{pullRequest} : grep { lc(($$_{headRepositoryOwner} // {})->{login} // '') eq lc $$one{owner} } @{ ($$found{pullRequests} // {})->{nodes} // [] };
    my @own = grep { !$off{ $$_{number} } } @some;
    my ($open) = grep { $$_{state} eq 'OPEN' } @own;
    # つないだものがあるときと、昔 main から出したものは、終わっていれば出さない
    my $main = defined $$one{branch} && $$one{branch} eq (($$found{defaultBranchRef} // {})->{name} // '');
    $$one{pull} = $open // ($$one{beside} || $main ? undef : $own[0]);
  }
}

# 1 行にする
sub line {
  my ($one) = @_;
  my $pull = $$one{pull};
  my $state = $$pull{state} eq 'OPEN' && $$pull{isDraft} ? 'draft' : lc $$pull{state};
  my $checks = $$pull{state} eq 'OPEN' ? { SUCCESS => 'passed', PENDING => 'running', EXPECTED => 'running' }->{ ($$pull{statusCheckRollup} // {})->{state} // '' } // ($$pull{statusCheckRollup} ? 'failed' : undef) : undef;
  my $asked = $$pull{state} eq 'OPEN' && ($$pull{reviewDecision} // '') eq 'CHANGES_REQUESTED';
  my $mark = $checks && { passed => '✓', running => '●', failed => '✕' }->{$checks};
  my $text = join ' ', "#$$pull{number}", $state eq 'open' ? () : t("state-$state"), $mark // ();
  my $detail = join '・', $$pull{title}, t("state-$state"), $checks ? t("card-$checks") : (), $asked ? t('review-changes') : ();
  my $tone = ($checks // '') eq 'failed' ? 'error' : $asked || ($checks // '') eq 'running' ? 'warning' : $state eq 'merged' || ($checks // '') eq 'passed' ? 'done' : '';
  return join "\t", map { plain($_) } $$one{task}, $text, $detail, $tone, $$pull{url};
}

run_main(sub {
  my (%groups, %made);
  push @{ $groups{"$$_{account}\n$$_{host}"} }, $_ for wanted();
  my $old = read_json('cards');
  for my $name (sort keys %groups) {
    my ($account, $host) = split /\n/, $name;
    local $ENV{PLUGIN_CONFIG_DIR} = encode_utf8($account);
    my @all = @{ $groups{$name} };
    my %shown;
    # gh が無い・つながらないときは、前のものを出す。1 つのホストにつながらなくても、ほかは新しくする。理由は、GitHub の画面に出る
    $made{$name} = eval {
      while (my @some = splice @all, 0, $MOST) { ask($host, @some) }
      [map { line($_) } grep { $$_{pull} && !$shown{"$$_{task} $$_{pull}{url}"}++ } @{ $groups{$name} }];
    } // $$old{$name} // [];
  }
  put("$DATA/cards.json", $JSON->encode(\%made));
  binmode STDOUT;
  print encode_utf8("$_\n") for map { @$_ } @made{ sort keys %made };
  # アプリを開き直した後の、見張りの続き
  if (-s "$DATA/watch.json") {
    require "$Bin/watching.pl";
    keep_watching();
  }
});
