use super::{graph::Graph, table::Table};

/// 表とグラフを突き合わせ、違反を人が読める文で返す。空なら合格。
pub fn check(table: &Table, graph: &Graph) -> Vec<String> {
    let mut out = vec![];
    for m in graph.members.keys() {
        if !table.crates.contains_key(m) {
            out.push(format!("{m}: 依存の表にない。新しい crate は boundaries.toml に役割と uses を書く"));
        }
    }
    for (name, entry) in &table.crates {
        if !graph.members.contains_key(name) {
            out.push(format!("{name}: 表にあるが workspace にない"));
            continue;
        }
        let Some(role) = table.roles.get(&entry.role) else {
            out.push(format!("{name}: 役割 {} が roles にない", entry.role));
            continue;
        };
        let deps = graph.direct_members(name);
        for dep in &deps {
            if !entry.uses.contains(dep) {
                out.push(format!(
                    "{name} → {dep}: 表の uses にない依存。要らなければ消す。要るなら boundaries.toml に足す"
                ));
                continue;
            }
            let dep_role = table.crates.get(dep).map(|e| e.role.as_str()).unwrap_or("?");
            if !role.may_use.iter().any(|r| r == dep_role) {
                out.push(format!("{name}（{}）→ {dep}（{dep_role}）: 役割の規則で禁止。直接呼ばず、port か出来事でつなぐ（ARCHITECTURE.md §1）", entry.role));
            }
        }
        for used in &entry.uses {
            if !deps.contains(used) {
                out.push(format!("{name}: uses の {used} は実際には使っていない。表から消す"));
            }
        }
        let all = graph.transitive_names(name);
        for f in role.forbid.iter().filter(|f| all.contains(*f)) {
            out.push(format!(
                "{name}: {f} が（推移的に）入っている。役割 {} では禁止。I/O は adapter に移す",
                entry.role
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;

    const TABLE: &str = r#"
        [roles.kernel]
        [roles.responsibility]
        may_use = ["kernel"]
        forbid = ["tauri"]
        [crates.k]
        role = "kernel"
        [crates.a]
        role = "responsibility"
        uses = ["k"]
        [crates.b]
        role = "responsibility"
        uses = ["k"]
    "#;

    fn graph(edges: &[(&str, &str)]) -> Graph {
        let mut direct: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (from, to) in edges {
            direct.entry(from.to_string()).or_default().insert(to.to_string());
        }
        Graph { members: ["k", "a", "b"].map(|n| (n.into(), n.into())).into(), direct, ..Default::default() }
    }

    #[test]
    fn allowed_edges_pass() {
        let t = toml::from_str(TABLE).unwrap();
        assert_eq!(check(&t, &graph(&[("a", "k"), ("b", "k")])), Vec::<String>::new());
    }

    #[test]
    fn an_external_namesake_neither_needs_nor_satisfies_a_workspace_edge() {
        let t = toml::from_str(TABLE).unwrap();
        let mut g = graph(&[("a", "external-b"), ("a", "external-k"), ("b", "k")]);
        g.names.insert("external-b".into(), "b".into());
        g.names.insert("external-k".into(), "k".into());
        assert_eq!(check(&t, &g), ["a: uses の k は実際には使っていない。表から消す"]);
        g.direct.get_mut("a").unwrap().insert("k".into());
        assert!(check(&t, &g).is_empty());
    }

    #[test]
    fn responsibility_crates_may_not_depend_on_each_other() {
        let t = toml::from_str(TABLE).unwrap();
        let v = check(&t, &graph(&[("a", "k"), ("b", "k"), ("a", "b")]));
        assert_eq!(v, ["a → b: 表の uses にない依存。要らなければ消す。要るなら boundaries.toml に足す"]);
    }

    #[test]
    fn listing_a_forbidden_edge_in_uses_is_not_enough() {
        let mut t: Table = toml::from_str(TABLE).unwrap();
        t.crates.get_mut("a").unwrap().uses.push("b".into());
        let v = check(&t, &graph(&[("a", "k"), ("b", "k"), ("a", "b")]));
        assert_eq!(
            v,
            [
                "a（responsibility）→ b（responsibility）: 役割の規則で禁止。直接呼ばず、port か出来事でつなぐ（ARCHITECTURE.md §1）"
            ]
        );
    }

    #[test]
    fn a_crate_cannot_opt_out_of_its_role() {
        let text = format!("{TABLE}\nexceptions = [\"a\"]");
        let error = toml::from_str::<Table>(&text).unwrap_err();
        assert!(error.message().contains("unknown field `exceptions`"), "{error}");
    }

    #[test]
    fn forbidden_external_crates_are_caught_transitively() {
        let t = toml::from_str(TABLE).unwrap();
        let v = check(&t, &graph(&[("a", "k"), ("b", "k"), ("a", "x"), ("x", "tauri")]));
        assert_eq!(v, ["a: tauri が（推移的に）入っている。役割 responsibility では禁止。I/O は adapter に移す"]);
    }

    #[test]
    fn unregistered_crates_and_stale_uses_are_reported() {
        let t = toml::from_str(TABLE).unwrap();
        let mut g = graph(&[("a", "k")]);
        g.members.insert("new".into(), "new".into());
        let v = check(&t, &g);
        assert!(v.iter().any(|m| m.starts_with("new: 依存の表にない")), "{v:?}");
        assert!(v.iter().any(|m| m.starts_with("b: uses の k は実際には使っていない")), "{v:?}");
    }
}
