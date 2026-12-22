use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// `cargo metadata --format-version 1` から取り出した依存のグラフ（dev-dependencies は含めない）。
#[derive(Debug, Default)]
pub struct Graph {
    /// workspace の crate の名前
    pub members: BTreeSet<String>,
    /// crate の名前 → 直接の依存（normal と build）の名前
    pub direct: BTreeMap<String, BTreeSet<String>>,
}

impl Graph {
    pub fn from_metadata(meta: &Value) -> Result<Self, String> {
        let name_of: BTreeMap<&str, &str> = meta["packages"]
            .as_array()
            .ok_or("packages がない")?
            .iter()
            .filter_map(|p| Some((p["id"].as_str()?, p["name"].as_str()?)))
            .collect();
        let members = meta["workspace_members"]
            .as_array()
            .ok_or("workspace_members がない")?
            .iter()
            .filter_map(|id| name_of.get(id.as_str()?).map(|n| n.to_string()))
            .collect();
        let mut direct = BTreeMap::new();
        for node in meta["resolve"]["nodes"].as_array().ok_or("resolve がない（--no-deps を付けない）")? {
            let Some(name) = node["id"].as_str().and_then(|id| name_of.get(id)) else { continue };
            let deps = node["deps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|d| d["dep_kinds"].as_array().into_iter().flatten().any(|k| k["kind"].as_str() != Some("dev")))
                .filter_map(|d| name_of.get(d["pkg"].as_str()?).map(|n| n.to_string()))
                .collect();
            direct.insert(name.to_string(), deps);
        }
        Ok(Self { members, direct })
    }

    /// 推移的な依存（自分は含まない）。
    pub fn transitive(&self, name: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<&str> = vec![name];
        while let Some(n) = stack.pop() {
            for d in self.direct.get(n).into_iter().flatten() {
                if seen.insert(d.clone()) {
                    stack.push(d);
                }
            }
        }
        seen
    }
}
