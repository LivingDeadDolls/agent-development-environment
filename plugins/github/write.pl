#!/usr/bin/perl
# コミットし、プッシュし、GitHub に書き込む。動くのは、ページで中身を見て押したときだけ（plugin.toml の page_only。CLI とほかのプラグインからは、アプリが断る）。
# 引数は、することと中身の JSON { act, host, … }。書いたものを JSON で返す
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
use JSON::PP ();
require "$Bin/common.pl";
our ($DATA, $JSON);

sub flag { return $_[0] ? JSON::PP::true : JSON::PP::false }

# GraphQL の mutation。どれも、名前(input: 名前Input) の形をしている。$back は、返してもらう項目
sub mutate {
  my ($host, $name, $input, $back) = @_;
  my $type = ucfirst($name) . 'Input';
  my ($said) = graphql($host, [\"mutation (\$input: $type!) { $name(input: \$input) { $back } }"], { input => $input }, limit => 60);
  return $JSON->decode($said)->{data}{$name};
}

# ターミナルで打ったときと同じ環境変数。コミットや送る前に動くもの（pre-commit・pre-push）は、利用者が .zshrc などで足した場所のコマンドを使う
sub shell_env {
  my ($code, $out) = run([env('SHELL') || '/bin/zsh', '-lic', 'echo; echo ---env---; /usr/bin/env -0'], limit => 20);
  my ($all) = $out =~ /\n---env---\n(.*)\z/s or return {};
  return { map { my ($name, $value) = split /=/, decode_utf8($_), 2; $name =~ /^(?:TASK_\w+|PWD|OLDPWD|SHLVL|_)$/ || !defined $value ? () : ($name => $value) } split /\0/, $all };
}

# 書き換える git。できなければ、$kind の理由にする。gh に認証を任せている（credential.helper）なら、選んだアカウントで送る
sub git_does {
  my ($kind, $words, %how) = @_;
  my ($code, $out, $err) = run(['git', @$words], limit => 600, env => { %{ shell_env() }, %{ account() } }, %how);
  return unless $code;
  my $said = decode_utf8("$err$out") =~ s/\s+\z//r;
  problem('nameless') if $said =~ /Please tell me who you are/;
  problem($kind, detail => length $said > 2000 ? substr($said, -2000) : $said);
}

# 今いる所と、コミット。見せた後に、ブランチやコミットが変わっていたら（エージェントが続きをコミットしたなど）、断る
sub shown {
  my ($ask) = @_;
  my $here = here();
  my $oid = git('rev-parse', '-q', '--verify', 'HEAD') // '';
  problem('moved') if grep { $$here{$_} ne ($$ask{$_} // '') } qw(host repo head from to) or $oid ne ($$ask{oid} // '');
  return ($here, $oid);
}

# 見せたコミットを、送り先のブランチに送る。もう送ってあれば、何もしない。強制はしない。
# HEAD で送ると、シェルを待つ間にエージェントがコミットしたものまで、公開してしまう
sub push_head {
  my ($here, $oid, $kind) = @_;
  my $sent = "refs/remotes/$$here{to}/$$here{head}";
  return if defined git('merge-base', '--is-ancestor', $oid, $sent);
  git_does($kind, ['push', $$here{to}, "$oid:refs/heads/$$here{head}"]);
  # git push -u と同じ。コミットの番号で送ると、付かない
  run(['git', 'branch', '--set-upstream-to', "$$here{to}/$$here{head}", $$here{branch}]);
}

my %WRITING = (
  # 標準の「ソース管理」と同じく、ステージしたものがあればそれだけ、無ければ全部をコミットする
  commit => sub {
    my ($ask) = @_;
    shown($ask);
    my $tree = tree();
    problem('moved') if $$tree{seen} ne ($$ask{seen} // '');
    problem('conflicted') if $$tree{conflicted};
    problem('nothing') unless $$tree{changed};
    my $message = $$ask{message} // '';
    die "message\n" unless $message =~ /\S/;
    git_does('commit', ['add', '--all']) unless $$tree{staged};
    # 標準入力から渡すと、# で始まる行も残る
    git_does('commit', ['commit', '--quiet', '--file=-'], input => encode_utf8($message));
    return {};
  },

  push => sub {
    my ($ask) = @_;
    my ($here, $oid) = shown($ask);
    problem('no-branch') if $$here{branch} eq '' || $oid eq '';
    push_head($here, $oid, 'push-only');
    return {};
  },

  # 今いるブランチの PR を作る。まだ送っていないコミットがあれば、送ってから
  create => sub {
    my ($ask) = @_;
    my ($here, $oid) = shown($ask);
    my $own = lc $$here{from} eq lc $$here{repo};
    problem('same-branch') if $own && $$ask{head} eq $$ask{base};
    push_head($here, $oid, 'push');
    my ($owner, $name) = split /\//, $$here{from};
    my $input = { repositoryId => $$ask{id}, baseRefName => $$ask{base}, headRefName => $own ? $$ask{head} : "$owner:$$ask{head}", title => $$ask{title}, body => $$ask{body}, draft => flag($$ask{draft}) };
    # 同じ持ち主のフォークは、名前だけでは見分けられない
    if (!$own) {
      my ($said) = graphql($$here{host}, [\'query ($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { id } }'], { owner => $owner, name => $name });
      $$input{headRepositoryId} = $JSON->decode($said)->{data}{repository}{id};
    }
    my $made = eval { mutate($$here{host}, 'createPullRequest', $input, 'pullRequest { number url }') } // problem('pushed', detail => reason($@));
    unlink map { "$DATA/kept/$_-" . draft_name($here) . '.json' } qw(draft handed);
    return $$made{pullRequest};
  },
);

run_main(sub {
  my $ask = $JSON->decode(encode_utf8($ARGV[0] // '{}'));
  my $act = $WRITING{ $$ask{act} // '' } or die "unknown: " . ($$ask{act} // '') . "\n";
  my $done = $act->($ask);
  # 書く前の返事を、もう見せない
  unlink map { glob "\Q$DATA\E/cache/$_-*" } qw(side pull issue search);
  binmode STDOUT;
  print $JSON->encode($done // {});
});
