#!/usr/bin/perl
# PR の題と説明を、AI に書いてもらう。書くのは、設定の「ソース管理」で選んだプラグイン（`text write`）で、どの AI かは知らない。
# 引数は、マージ先のブランチと、PR のひな形。書いたものは、エージェントが渡した下書き（draft.pl）と同じ所に置く。
# 利用者が書いているものがあれば、そちらは残り、どちらを使うかは利用者が選ぶ。GitHub には何も書かない
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
use Time::HiRes 'time';
require "$Bin/common.pl";
our ($DATA, $JSON);

# 渡す差分の長さの上限（バイト）
my $MOST = 48_000;
# 中身を渡さないもの。鍵の入っていそうなファイルと、読んでも分からない、作り直されるもの
my @SKIPPED = map { ":(exclude,glob,icase)**/$_" } qw(.env .env.* *.pem *.key *.p12 id_rsa* id_ed25519* *.lock package-lock.json pnpm-lock.yaml go.sum *.min.js *.min.css *.snap *.svg);

my $HOW = <<~'HOW';
  Write the title and the description of a GitHub pull request for this branch.
  - The first line is the title: at most 70 characters, no trailing period, no label such as "Title:". Follow the style of <commits>.
  - Leave one blank line, then write the description in Markdown: what changes for the people who use it, and why. A few short paragraphs or bullets. Do not list every file.
  - If <template> is given, keep its headings and their order, and fill them in. Leave a checkbox unchecked unless the material shows it was done.
  - Say only what the material shows. Do not claim that something was tested unless it says so.
  - Write in the language of <commits>. If it is unclear, write in %s.
  - Output only the title and the description.
  HOW

sub part { my ($name, $text) = @_; return ($text // '') =~ /\S/ ? "<$name>\n$text\n</$name>\n" : '' }

sub material {
  my ($here, $base, $template) = @_;
  my $from = "refs/remotes/$$here{remote}/$base";
  problem('gone', detail => $base) unless defined git('rev-parse', '-q', '--verify', $from);
  my $diff = git('diff', '--no-color', '--no-ext-diff', '--no-textconv', "$from...HEAD", '--', '.', @SKIPPED) // '';
  my $bytes = encode_utf8($diff);
  # 文字の途中で切れた終わりは、除く
  $diff = decode_utf8(substr($bytes, 0, $MOST), Encode::FB_QUIET) . "\n(cut)" if length $bytes > $MOST;
  my @issues = map { "#$$_{number} $$_{title}" } grep { $$_{view} eq 'issue' && !$$_{off} } @{ links()->{ env('TASK_ID') } // [] };
  return join '',
    part(branch => "$$here{branch} -> $base"),
    part(commits => git('log', '-30', '--reverse', '--format=%B', "$from..HEAD")),
    part(issues => join "\n", @issues),
    part(template => $template),
    part(files => git('diff', '--no-ext-diff', '--no-textconv', '--stat=120', "$from...HEAD")),
    part(diff => $diff);
}

run_main(sub {
  my ($base, $template) = @ARGV;
  my $here = here();
  my $how = sprintf $HOW, { ja => 'Japanese' }->{ env('TASK_LANGUAGE') } // 'English';
  my $material = encode_utf8(material($here, $base // '', $template));
  my ($title, $body);
  # 題だけで終わることがあるので、もう 1 回だけ頼む
  for (1 .. 2) {
    my ($code, $out, $err) = run([env('TASK_CLI'), 'text', 'write', $how, '--task', env('TASK_ID')], input => $material, limit => 180);
    die decode_utf8($err) if $code;
    ($title, $body) = decode_utf8($out) =~ /\A\s*(\S[^\n]*)\n(.*)\z/s;
    last if ($body // '') =~ /\S/;
  }
  problem('no-words') unless ($body // '') =~ /\S/;
  # 見出しの印や、全体を囲む記号を付けてくることがある。「#12 の続き」や「`a` を直す」は、そのまま
  $title =~ s/^(?:#+\s+)?(?:title:\s*)?|\s+$//gi;
  $title =~ s/^(\*\*|["'`])((?:(?!\1).)+)\1$/$2/;
  my $draft = { title => $title, body => $body =~ s/\A\s+|\s+\z//gr, at => time };
  mkdir "$DATA/kept";
  put("$DATA/kept/handed-" . draft_name($here) . '.json', $JSON->encode($draft));
});
