use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// `cargo metadata` から取り出した依存のグラフ（dev-dependencies は含めない）。
/// 同じ名前の別の版があるので、頂点は名前ではなく package ID で持つ。
#[derive(Debug, Default)]
pub struct Graph {
    /// package ID → crate の名前
    pub names: BTreeMap<String, String>,
    /// workspace の crate の名前 → package ID
    pub members: BTreeMap<String, String>,
    /// package ID → 直接の依存（normal と build）の package ID
    pub direct: BTreeMap<String, BTreeSet<String>>,
}

impl Graph {
    pub fn from_metadata(meta: &Value) -> Result<Self, String> {
        fn list<'a>(v: &'a Value, what: &str) -> Result<&'a [Value], String> {
            v.as_array().map(Vec::as_slice).ok_or_else(|| format!("{what} がない"))
        }
        let id = |v: &Value| v.as_str().map(String::from);
        let names: BTreeMap<String, String> = list(&meta["packages"], "packages")?
            .iter()
            .filter_map(|p| Some((id(&p["id"])?, id(&p["name"])?)))
            .collect();
        let members = list(&meta["workspace_members"], "workspace_members")?
            .iter()
            .filter_map(|m| Some((names.get(m.as_str()?)?.clone(), id(m)?)))
            .collect();
        let mut direct = BTreeMap::new();
        for node in list(&meta["resolve"]["nodes"], "resolve（--no-deps を付けない）")? {
            let deps = node["deps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|d| d["dep_kinds"].as_array().into_iter().flatten().any(|k| k["kind"].as_str() != Some("dev")))
                .filter_map(|d| id(&d["pkg"]))
                .collect();
            direct.insert(id(&node["id"]).ok_or("node に id がない")?, deps);
        }
        Ok(Self { names, members, direct })
    }

    /// workspace 内への直接の依存。名前が同じ外部パッケージは含めない。
    pub fn direct_members(&self, member: &str) -> BTreeSet<String> {
        self.members
            .get(member)
            .and_then(|id| self.direct.get(id))
            .into_iter()
            .flatten()
            .filter_map(|id| {
                let name = self.name(id);
                (self.members.get(&name) == Some(id)).then_some(name)
            })
            .collect()
    }

    /// workspace の crate の、推移的な依存の名前（自分は含まない）。
    pub fn transitive_names(&self, member: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<&String> = self.members.get(member).into_iter().collect();
        while let Some(id) = stack.pop() {
            stack.extend(self.direct.get(id).into_iter().flatten().filter(|d| seen.insert((*d).clone())));
        }
        seen.iter().map(|id| self.name(id)).collect()
    }

    fn name(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_else(|| id.into())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn versions_of_the_same_crate_stay_apart() {
        let dep = |pkg: &str| json!({ "pkg": pkg, "dep_kinds": [{ "kind": null }] });
        let package = |id: &str, name: &str| json!({ "id": id, "name": name });
        let meta = json!({
            "packages": [
                package("k", "kernel"), package("x@1", "x"), package("x@2", "x"),
                package("t", "tokio"), package("s", "serde"),
            ],
            "workspace_members": ["k"],
            "resolve": { "nodes": [
                { "id": "k", "deps": [dep("x@1")] },
                { "id": "x@1", "deps": [dep("t")] },
                { "id": "x@2", "deps": [dep("s")] },
                { "id": "t", "deps": [] },
                { "id": "s", "deps": [] },
            ] },
        });
        let graph = Graph::from_metadata(&meta).unwrap();
        assert!(graph.direct_members("kernel").is_empty());
        assert_eq!(graph.transitive_names("kernel"), ["tokio".into(), "x".into()].into());
    }
}
