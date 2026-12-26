//! ファイルの中の、関数や型などの名前。書き方の決まりから見つける（言語サーバーは使わない。入れなくても、開いてすぐに使える）。

use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SymbolKind {
    Function,
    /// 型・クラス・モジュールなど
    Type,
    /// 定数や変数
    Value,
}

/// 名前 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// 1 から
    pub line: u32,
    /// 1 から。UTF-16 の番号
    pub column: u32,
}

/// 名前の決まり。1 つ目のかっこが名前。行の頭（`^`）から合わせる。
type Rule = (SymbolKind, &'static str);
use SymbolKind::{Function, Type, Value};

const RUST: &[Rule] = &[
    (
        Function,
        r#"^[ \t]*(?:pub(?:\([^)\n]*\))?[ \t]+)?(?:(?:default|const|async|unsafe|extern(?:[ \t]+"[^"\n]*")?)[ \t]+)*fn[ \t]+(\w+)"#,
    ),
    (Function, r"^[ \t]*macro_rules![ \t]*(\w+)"),
    (Type, r"^[ \t]*(?:pub(?:\([^)\n]*\))?[ \t]+)?(?:unsafe[ \t]+)?(?:struct|enum|union|trait|type|mod)[ \t]+(\w+)"),
    (Value, r"^[ \t]*(?:pub(?:\([^)\n]*\))?[ \t]+)?(?:const|static(?:[ \t]+mut)?)[ \t]+(\w+)[ \t]*:"),
];
const SCRIPT: &[Rule] = &[
    (
        Function,
        r"^[ \t]*(?:export[ \t]+)?(?:default[ \t]+)?(?:declare[ \t]+)?(?:async[ \t]+)?function[ \t]*\*?[ \t]*([\w$]+)",
    ),
    // クラスの中のメソッド
    (
        Function,
        r"^[ \t]+(?:(?:public|private|protected|static|override|async|get|set)[ \t]+)*\*?(#?[\w$]+)[ \t]*(?:<[^>\n]*>)?\([^\n]*\)[ \t]*(?::[^\n{]+)?\{[ \t]*(?:[^\n]*\}[ \t]*)?$",
    ),
    (
        Type,
        r"^[ \t]*(?:export[ \t]+)?(?:default[ \t]+)?(?:declare[ \t]+)?(?:abstract[ \t]+)?(?:const[ \t]+)?(?:class|interface|enum|namespace|type)[ \t]+([\w$]+)",
    ),
    // 関数の中の変数は、並べない
    (Value, r"^(?:export[ \t]+)?(?:declare[ \t]+)?(?:const|let|var)[ \t]+([\w$]+)"),
];
/// `<script>` の中で、1 段下がっているもの
const PAGE: &[Rule] = &[(Value, r"^(?:  |\t)(?:export[ \t]+)?(?:const|let|var)[ \t]+([\w$]+)")];
const PYTHON: &[Rule] = &[
    (Function, r"^[ \t]*(?:async[ \t]+)?def[ \t]+(\w+)"),
    (Type, r"^[ \t]*class[ \t]+(\w+)"),
    (Value, r"^([A-Za-z_]\w*)[ \t]*(?::[^=\n]+)?=[^=]"),
];
const GO: &[Rule] = &[
    (Function, r"^func[ \t]+(?:\([^)\n]*\)[ \t]*)?(\w+)"),
    (Type, r"^(?:type)?[ \t]+(\w+)(?:\[[^\]\n]*\])?[ \t]+(?:struct|interface|func)\b"),
    (Type, r"^type[ \t]+(\w+)"),
    (Value, r"^(?:var|const)[ \t]+(\w+)"),
];
const SWIFT: &[Rule] = &[
    (
        Function,
        r"^[ \t]*(?:(?:@\w+(?:\([^)\n]*\))?|public|private|fileprivate|internal|open|static|class|final|override|mutating|nonisolated)[ \t]+)*func[ \t]+(\w+)",
    ),
    (
        Type,
        r"^[ \t]*(?:(?:@\w+(?:\([^)\n]*\))?|public|private|fileprivate|internal|open|final|indirect)[ \t]+)*(?:class|struct|enum|protocol|extension|actor|typealias)[ \t]+([A-Z]\w*)",
    ),
    (Value, r"^(?:(?:public|private|fileprivate|internal)[ \t]+)*(?:let|var)[ \t]+(\w+)"),
];
const KOTLIN: &[Rule] = &[
    (Function, r"^[ \t]*(?:(?:@\w+|\w+)[ \t]+)*fun[ \t]+(?:<[^>\n]*>[ \t]*)?(?:[\w.<>?]+\.)?(\w+)"),
    (Type, r"^[ \t]*(?:(?:@\w+|\w+)[ \t]+)*(?:class|interface|object|typealias)[ \t]+(\w+)"),
    (Value, r"^(?:(?:public|private|internal|const)[ \t]+)*(?:val|var)[ \t]+(\w+)"),
];
const JAVA: &[Rule] = &[
    (
        Function,
        r"^[ \t]+(?:(?:public|private|protected|internal|static|final|abstract|synchronized|virtual|override|async|sealed|partial|native|default)[ \t]+)+(?:<[^>\n]*>[ \t]*)?[\w<>\[\],.?]+(?:[ \t]*<[^\n(]*>)?[ \t]+(\w+)[ \t]*\(",
    ),
    (
        Type,
        r"^[ \t]*(?:(?:@\w+|public|private|protected|internal|static|final|abstract|sealed|partial|readonly)[ \t]+)*(?:class|interface|@interface|enum|record|struct|namespace)[ \t]+(\w+)",
    ),
];
const PHP: &[Rule] = &[
    (Function, r"^[ \t]*(?:(?:public|private|protected|static|final|abstract)[ \t]+)*function[ \t]+&?(\w+)"),
    (Type, r"^[ \t]*(?:(?:final|abstract|readonly)[ \t]+)*(?:class|interface|trait|enum)[ \t]+(\w+)"),
    (Value, r"^[ \t]*(?:(?:public|private|protected|final)[ \t]+)*const[ \t]+(\w+)"),
];
const RUBY: &[Rule] = &[
    (Function, r"^[ \t]*def[ \t]+(?:self\.)?([\w?!=]+)"),
    (Type, r"^[ \t]*(?:class|module)[ \t]+([\w:]+)"),
    (Value, r"^[ \t]*([A-Z][A-Z0-9_]+)[ \t]*=[^=]"),
];
const C: &[Rule] = &[
    // 宣言だけの行（; で終わる）は、並べない
    (Function, r"^(?:[\w*&:<>,~]+[ \t]+)+[*&]*([\w:~]+)[ \t]*\([^;\n]*$"),
    (Function, r"^[ \t]*#[ \t]*define[ \t]+(\w+)\("),
    (
        Type,
        r"^[ \t]*(?:typedef[ \t]+)?(?:struct|class|enum(?:[ \t]+class)?|union|namespace|@interface|@protocol|@implementation)[ \t]+(\w+)[^;\n]*$",
    ),
    (Value, r"^[ \t]*#[ \t]*define[ \t]+(\w+)(?:[ \t]|$)"),
];
const SHELL: &[Rule] =
    &[(Function, r"^[ \t]*(?:function[ \t]+)?([\w-]+)[ \t]*\(\)"), (Function, r"^[ \t]*function[ \t]+([\w-]+)")];
const LUA: &[Rule] = &[(Function, r"^[ \t]*(?:local[ \t]+)?function[ \t]+([\w.:]+)"), (Value, r"^local[ \t]+(\w+)")];
const ELIXIR: &[Rule] = &[
    (Function, r"^[ \t]*(?:defp?|defmacrop?)[ \t]+([\w?!]+)"),
    (Type, r"^[ \t]*(?:defmodule|defprotocol)[ \t]+([\w.]+)"),
];
const ZIG: &[Rule] = &[
    (Function, r"^[ \t]*(?:(?:pub|export|inline|extern)[ \t]+)*fn[ \t]+(\w+)"),
    (Value, r"^(?:pub[ \t]+)?(?:const|var)[ \t]+(\w+)"),
];
const SQL: &[Rule] = &[(
    Type,
    r#"(?i)^[ \t]*create[ \t]+(?:or[ \t]+replace[ \t]+)?(?:temp(?:orary)?[ \t]+)?(?:unique[ \t]+)?(?:table|view|materialized[ \t]+view|function|procedure|type|index|trigger)[ \t]+(?:if[ \t]+not[ \t]+exists[ \t]+)?["`\[]?([\w.]+)"#,
)];
const DART: &[Rule] = &[
    (Type, r"^[ \t]*(?:(?:abstract|sealed|base|final)[ \t]+)*(?:class|mixin|enum|extension|typedef)[ \t]+(\w+)"),
    (
        Function,
        r"^[ \t]*(?:(?:static|external|@override)[ \t]+)*[\w<>?,]+[ \t]+(\w+)[ \t]*\([^;\n]*(?:\{|=>|async|,)[ \t]*$",
    ),
];

/// 拡張子 → 決まり。
const LANGUAGES: &[(&[&str], &[Rule])] = &[
    (&["rs"], RUST),
    (&["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "svelte", "vue", "astro"], SCRIPT),
    (&["svelte", "vue", "astro"], PAGE),
    (&["py", "pyi"], PYTHON),
    (&["go"], GO),
    (&["swift"], SWIFT),
    (&["kt", "kts"], KOTLIN),
    (&["java", "cs", "scala"], JAVA),
    (&["php"], PHP),
    (&["rb", "rake"], RUBY),
    (&["c", "h", "cc", "cpp", "cxx", "hpp", "hh", "m", "mm"], C),
    (&["sh", "bash", "zsh"], SHELL),
    (&["lua"], LUA),
    (&["ex", "exs"], ELIXIR),
    (&["zig"], ZIG),
    (&["sql"], SQL),
    (&["dart"], DART),
];

/// 名前のように見えるが、違うもの（`if (…) {` は、メソッドと同じ形）。
const WORDS: &[&str] =
    &["if", "for", "while", "switch", "catch", "return", "function", "else", "do", "try", "with", "await", "sizeof"];

static RULES: LazyLock<HashMap<&str, Vec<(SymbolKind, Regex)>>> = LazyLock::new(|| {
    let ready = |rules: &[Rule]| -> Vec<_> {
        rules.iter().map(|(kind, rule)| (*kind, Regex::new(&format!("(?m){rule}")).expect("a rule is valid"))).collect()
    };
    let mut all = HashMap::<_, Vec<_>>::new();
    for (name, rules) in LANGUAGES.iter().flat_map(|(names, rules)| names.iter().map(move |name| (*name, *rules))) {
        all.entry(name).or_default().extend(ready(rules));
    }
    all
});

/// 名前を並べられるファイルか。
pub fn has_symbols(path: &str) -> bool {
    RULES.contains_key(extension(path))
}

fn extension(path: &str) -> &str {
    path.rsplit('/').next().and_then(|name| name.rsplit_once('.')).map_or("", |(_, extension)| extension)
}

/// ファイルの中の名前を、上から順に。知らない拡張子なら空。
pub fn symbols(path: &str, text: &str) -> Vec<Symbol> {
    let rules = RULES.get(extension(path)).map(Vec::as_slice).unwrap_or_default();
    let named = |(kind, rule): &(SymbolKind, Regex)| {
        let kind = *kind;
        rule.captures_iter(text)
            .filter_map(|found| found.get(1))
            .map(move |name| (name.start(), kind, name.as_str()))
            .collect::<Vec<_>>()
    };
    let mut all: Vec<_> = rules.iter().flat_map(named).filter(|(_, _, name)| !WORDS.contains(name)).collect();
    all.sort_by_key(|(at, _, _)| *at);
    // 2 つの決まりに合ったら、先に書いたほう
    all.dedup_by_key(|(at, _, _)| *at);
    let (mut line, mut start, mut seen) = (1, 0, 0);
    all.into_iter()
        .map(|(at, kind, name)| {
            for (end, _) in text[seen..at].match_indices('\n') {
                (line, start) = (line + 1, seen + end + 1);
            }
            seen = at;
            let column = text[start..at].encode_utf16().count() as u32 + 1;
            Symbol { name: name.into(), kind, line, column }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `種類 名前 行:桁` にして比べる。
    fn listed(path: &str, text: &str) -> Vec<String> {
        let letter = |kind| match kind {
            Function => 'f',
            Type => 't',
            Value => 'v',
        };
        symbols(path, text).iter().map(|s| format!("{} {} {}:{}", letter(s.kind), s.name, s.line, s.column)).collect()
    }

    #[test]
    fn names_are_found_by_how_they_are_written() {
        let rust = "use a;\n\npub(crate) const MOST: usize = 1;\npub struct Name<T> {}\nimpl Name {\n    pub async unsafe fn new() {}\n    const fn one() {}\n}\nmacro_rules! m { () => {} }\n// fn no()\nlet fn_x = 1;";
        assert_eq!(listed("src/a.rs", rust), ["v MOST 3:18", "t Name 4:12", "f new 6:25", "f one 7:14", "f m 9:14"]);

        let script = "export default async function load<T>(a) {\n  const inner = 1;\n  if (a) {\n  }\n}\nexport const T = 1, x = 2;\nexport abstract class Panel {\n  static async open(id: number): Promise<void> {\n  }\n  #turn() { return 1; }\n}\nexport type Row = {};\n";
        assert_eq!(
            listed("a.ts", script),
            ["f load 1:31", "v T 6:14", "t Panel 7:23", "f open 8:16", "f #turn 10:3", "t Row 12:13"]
        );
        let page = "<script>\n  let { a } = $props();\n  let c = 1;\n  function b() {\n    let d;\n  }\n</script>";
        assert_eq!(listed("A.svelte", page), ["v c 3:7", "f b 4:12"]);
        assert_eq!(
            listed("a.py", "LIMIT = 3\nclass A(B):\n    async def go(self):\n        x = 1\n"),
            ["v LIMIT 1:1", "t A 2:7", "f go 3:15"]
        );
        assert_eq!(
            listed("a.go", "type Store struct {\n}\nfunc (s *Store) Get(k string) {\n}\nfunc New() {}\n"),
            ["t Store 1:6", "f Get 3:17", "f New 5:6"]
        );
        assert_eq!(
            listed(
                "A.java",
                "public class A {\n    public static List<String> of(int a) {\n        return x(1);\n    }\n}"
            ),
            ["t A 1:14", "f of 2:32"]
        );
        assert_eq!(
            listed("a.c", "#define MAX 3\nint add(int a);\nstatic int *add(int a)\n{\n  call(a);\n}\nstruct point {\n"),
            ["v MAX 1:9", "f add 3:13", "t point 7:8"]
        );
        assert_eq!(listed("a.sql", "CREATE TABLE IF NOT EXISTS \"users\" (id int);"), ["t users 1:29"]);
    }

    #[test]
    fn the_column_counts_as_the_screen_does_and_other_files_have_none() {
        assert_eq!(listed("a.rs", "/* 😀 */\n\tfn 名前() {}\n"), ["f 名前 2:5"]);
        assert!(has_symbols("x/a.test.ts") && !has_symbols("README.md") && !has_symbols("Makefile"));
        assert_eq!(symbols("README.md", "# fn a()"), []);
    }
}
