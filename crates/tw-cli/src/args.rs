//! Tiny `--key value` argument reader.

use std::collections::HashMap;

pub struct Args {
    pub cmd: String,
    map: HashMap<String, String>,
    flags: Vec<String>,
}

impl Args {
    pub fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
        let _prog = it.next();
        let cmd = it.next().unwrap_or_else(|| "help".into());
        let mut map = HashMap::new();
        let mut flags = Vec::new();
        let rest: Vec<String> = it.collect();
        let mut i = 0;
        while i < rest.len() {
            let a = &rest[i];
            let Some(k) = a.strip_prefix("--") else {
                return Err(format!("unexpected argument {a:?}"));
            };
            if i + 1 < rest.len() && !rest[i + 1].starts_with("--") {
                map.insert(k.to_string(), rest[i + 1].clone());
                i += 2;
            } else {
                flags.push(k.to_string());
                i += 1;
            }
        }
        Ok(Args { cmd, map, flags })
    }

    pub fn get(&self, k: &str) -> Option<&str> {
        self.map.get(k).map(|s| s.as_str())
    }

    pub fn str_or(&self, k: &str, d: &str) -> String {
        self.get(k).unwrap_or(d).to_string()
    }

    pub fn num<T: std::str::FromStr>(&self, k: &str, d: T) -> Result<T, String> {
        match self.get(k) {
            None => Ok(d),
            Some(v) => v.parse().map_err(|_| format!("--{k}: not a number: {v:?}")),
        }
    }

    pub fn flag(&self, k: &str) -> bool {
        self.flags.iter().any(|f| f == k)
    }
}
