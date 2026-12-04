//! Minimal JSON writer, enough for the API and result files.

use std::fmt::Write;

pub struct Json {
    pub out: String,
    first: Vec<bool>,
}

impl Default for Json {
    fn default() -> Self {
        Json { out: String::new(), first: Vec::new() }
    }
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl Json {
    fn sep(&mut self) {
        if let Some(f) = self.first.last_mut() {
            if *f {
                *f = false;
            } else {
                self.out.push(',');
            }
        }
    }
    pub fn open_obj(&mut self) {
        self.sep();
        self.out.push('{');
        self.first.push(true);
    }
    pub fn close_obj(&mut self) {
        self.out.push('}');
        self.first.pop();
    }
    pub fn open_arr(&mut self) {
        self.sep();
        self.out.push('[');
        self.first.push(true);
    }
    pub fn close_arr(&mut self) {
        self.out.push(']');
        self.first.pop();
    }
    pub fn key(&mut self, k: &str) {
        self.sep();
        self.out.push_str(&escape(k));
        self.out.push(':');
        // The value that follows must not add another separator.
        if let Some(f) = self.first.last_mut() {
            *f = true;
        }
    }
    pub fn raw(&mut self, v: &str) {
        self.sep();
        self.out.push_str(v);
    }
    pub fn str(&mut self, v: &str) {
        let e = escape(v);
        self.raw(&e);
    }
    pub fn int(&mut self, v: i64) {
        self.raw(&v.to_string());
    }
    pub fn num(&mut self, v: f64) {
        if v.is_finite() {
            self.raw(&format!("{v}"));
        } else {
            self.raw("null");
        }
    }
    pub fn bool(&mut self, v: bool) {
        self.raw(if v { "true" } else { "false" });
    }
    /// Close out a key/value: restore "not first" so the next key gets a comma.
    pub fn kv_str(&mut self, k: &str, v: &str) {
        self.key(k);
        self.str(v);
    }
    pub fn kv_int(&mut self, k: &str, v: i64) {
        self.key(k);
        self.int(v);
    }
    pub fn kv_num(&mut self, k: &str, v: f64) {
        self.key(k);
        self.num(v);
    }
    pub fn kv_bool(&mut self, k: &str, v: bool) {
        self.key(k);
        self.bool(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_and_array() {
        let mut j = Json::default();
        j.open_obj();
        j.kv_str("a", "x\"y");
        j.kv_int("b", 2);
        j.key("c");
        j.open_arr();
        j.int(1);
        j.int(2);
        j.close_arr();
        j.close_obj();
        assert_eq!(j.out, r#"{"a":"x\"y","b":2,"c":[1,2]}"#);
    }
}
