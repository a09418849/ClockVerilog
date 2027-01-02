//! Small, bounded JSON codec for stdio messages. Keep request ids lossless.
use std::collections::BTreeMap;
#[derive(Debug, Default, Clone, PartialEq)]
pub enum Value {
    Object(BTreeMap<String, Value>),
    Array(Vec<Value>),
    String(String),
    Number(String),
    Bool(bool),
    #[default]
    Null,
}
impl Value {
    pub fn text(&self) -> &str {
        if let Self::String(s) = self {
            s
        } else {
            ""
        }
    }
    pub fn integer(&self) -> Option<i64> {
        if let Self::Number(n) = self {
            n.parse().ok()
        } else {
            None
        }
    }
    pub fn list(&self) -> &[Self] {
        if let Self::Array(a) = self {
            a
        } else {
            &[]
        }
    }
    pub fn encode(&self) -> String {
        match self {
            Self::Object(m) => format!(
                "{{{}}}",
                m.iter()
                    .map(|(k, v)| format!("{}:{}", quote(k), v.encode()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Self::Array(a) => array(a.iter().map(Self::encode)),
            Self::String(s) => quote(s),
            Self::Number(s) => s.clone(),
            Self::Bool(b) => b.to_string(),
            Self::Null => "null".into(),
        }
    }
}
impl std::ops::Index<&str> for Value {
    type Output = Self;
    fn index(&self, k: &str) -> &Self {
        if let Self::Object(m) = self {
            m.get(k).unwrap_or(&Self::Null)
        } else {
            &Self::Null
        }
    }
}
pub fn array(it: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", it.into_iter().collect::<Vec<_>>().join(","))
}
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
pub fn parse(src: &str) -> Option<Value> {
    let mut p = Parser(src);
    let v = p.value(0)?;
    p.ws();
    p.0.is_empty().then_some(v)
}
struct Parser<'a>(&'a str);
impl Parser<'_> {
    fn ws(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\r', '\n', '\t']);
    }
    fn eat(&mut self, token: &str) -> bool {
        if let Some(rest) = self.0.strip_prefix(token) {
            self.0 = rest;
            true
        } else {
            false
        }
    }
    fn hex(&mut self) -> Option<u16> {
        let h = self.0.get(..4)?;
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.0 = &self.0[4..];
        u16::from_str_radix(h, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        self.eat("\"").then_some(())?;
        let mut s = String::new();
        loop {
            let n = self.0.find(|c: char| c == '"' || c == '\\' || c < ' ')?;
            s.push_str(&self.0[..n]);
            self.0 = &self.0[n..];
            if self.eat("\"") {
                return Some(s);
            }
            self.eat("\\").then_some(())?;
            let c = self.0.chars().next()?;
            self.0 = &self.0[c.len_utf8()..];
            s.push(match c {
                '"' | '\\' | '/' => c,
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'u' => {
                    let a = self.hex()?;
                    if (0xd800..=0xdbff).contains(&a) {
                        self.eat("\\u").then_some(())?;
                        let b = self.hex()?;
                        (0xdc00..=0xdfff).contains(&b).then_some(())?;
                        char::from_u32(65536 + 1024 * (a as u32 - 0xd800) + b as u32 - 0xdc00)?
                    } else {
                        char::from_u32(a as u32)?
                    }
                }
                _ => return None,
            })
        }
    }
    fn digits(&mut self) -> Option<()> {
        let n = self.0.len();
        self.0 = self.0.trim_start_matches(|c: char| c.is_ascii_digit());
        (self.0.len() < n).then_some(())
    }
    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > 96 {
            return None;
        }
        self.ws();
        if self.eat("{") {
            let mut m = BTreeMap::new();
            self.ws();
            if !self.eat("}") {
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.ws();
                    self.eat(":").then_some(())?;
                    m.insert(k, self.value(depth + 1)?);
                    self.ws();
                    if self.eat("}") {
                        break;
                    }
                    self.eat(",").then_some(())?;
                }
            }
            return Some(Value::Object(m));
        }
        if self.eat("[") {
            let mut a = vec![];
            self.ws();
            if !self.eat("]") {
                loop {
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    if self.eat("]") {
                        break;
                    }
                    self.eat(",").then_some(())?;
                }
            }
            return Some(Value::Array(a));
        }
        if self.0.starts_with('"') {
            return self.string().map(Value::String);
        }
        if self.eat("true") {
            return Some(Value::Bool(true));
        }
        if self.eat("false") {
            return Some(Value::Bool(false));
        }
        if self.eat("null") {
            return Some(Value::Null);
        }
        let start = self.0;
        self.eat("-");
        if !self.eat("0") {
            self.digits()?
        }
        if self.eat(".") {
            self.digits()?
        }
        if self.eat("e") || self.eat("E") {
            if !self.eat("-") {
                self.eat("+");
            }
            self.digits()?;
        }
        Some(Value::Number(start[..start.len() - self.0.len()].into()))
    }
}
#[test]
fn codec() {
    let src = r#"{"id":-12,"n":[1.2e+3,true,false,null],"s":"\u4e2d\ud83d\ude00\n"}"#;
    let v = parse(src).unwrap();
    assert_eq!(v["s"].text(), "中😀\n");
    assert_eq!(parse(&v.encode()).unwrap(), v);
    for s in [r#""\ud800""#, "01", "[]x", "1e", "[1,]", "{", "1.", "1+2"] {
        assert!(parse(s).is_none())
    }
}
