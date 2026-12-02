//! Minimal, dependency free XML pull parser and a tiny DOM.
//!
//! MSPDI documents are simple: elements, attributes and text. This parser
//! handles XML declarations, comments, CDATA, self closing tags and the five
//! predefined entities plus numeric character references. Namespace prefixes are
//! stripped so `ns:Task` and `Task` are the same element.

use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub attrs: BTreeMap<String, String>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    pub fn new(name: impl Into<String>) -> Self {
        Node {
            name: name.into(),
            attrs: BTreeMap::new(),
            children: Vec::new(),
            text: String::new(),
        }
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(|s| s.as_str())
    }

    /// Trimmed text of the first child element with this name.
    pub fn text_of(&self, name: &str) -> Option<&str> {
        self.child(name).map(|c| c.text.trim())
    }

    pub fn num_of(&self, name: &str) -> Option<f64> {
        self.text_of(name).and_then(|t| t.parse().ok())
    }

    pub fn int_of(&self, name: &str) -> Option<i64> {
        self.num_of(name).map(|v| v as i64)
    }

    pub fn bool_of(&self, name: &str) -> Option<bool> {
        self.text_of(name)
            .map(|t| t == "1" || t.eq_ignore_ascii_case("true"))
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
        self_closing: bool,
    },
    End {
        name: String,
    },
    Text(String),
}

pub struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Self {
        Parser {
            s: input.as_bytes(),
            pos: 0,
        }
    }

    fn peek(&self, off: usize) -> Option<u8> {
        self.s.get(self.pos + off).copied()
    }

    fn starts_with(&self, pat: &[u8]) -> bool {
        self.s.len() >= self.pos + pat.len() && &self.s[self.pos..self.pos + pat.len()] == pat
    }

    fn skip_until(&mut self, pat: &[u8]) -> Result<(), String> {
        while self.pos + pat.len() <= self.s.len() {
            if &self.s[self.pos..self.pos + pat.len()] == pat {
                self.pos += pat.len();
                return Ok(());
            }
            self.pos += 1;
        }
        Err(format!("unterminated construct, expected {:?}", String::from_utf8_lossy(pat)))
    }

    pub fn next_event(&mut self) -> Option<Result<Event, String>> {
        loop {
            if self.pos >= self.s.len() {
                return None;
            }
            if self.s[self.pos] != b'<' {
                let start = self.pos;
                while self.pos < self.s.len() && self.s[self.pos] != b'<' {
                    self.pos += 1;
                }
                let raw = match std::str::from_utf8(&self.s[start..self.pos]) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(format!("invalid utf-8: {e}"))),
                };
                if raw.trim().is_empty() {
                    continue;
                }
                return Some(Ok(Event::Text(unescape(raw))));
            }

            // Comments, CDATA, processing instructions, doctype.
            if self.starts_with(b"<!--") {
                self.pos += 4;
                if let Err(e) = self.skip_until(b"-->") {
                    return Some(Err(e));
                }
                continue;
            }
            if self.starts_with(b"<![CDATA[") {
                self.pos += 9;
                let start = self.pos;
                while self.pos + 3 <= self.s.len() && &self.s[self.pos..self.pos + 3] != b"]]>" {
                    self.pos += 1;
                }
                let raw = String::from_utf8_lossy(&self.s[start..self.pos]).to_string();
                self.pos = (self.pos + 3).min(self.s.len());
                return Some(Ok(Event::Text(raw)));
            }
            if self.starts_with(b"<?") || self.starts_with(b"<!") {
                if let Err(e) = self.skip_until(b">") {
                    return Some(Err(e));
                }
                continue;
            }

            if self.starts_with(b"</") {
                self.pos += 2;
                let start = self.pos;
                while self.pos < self.s.len() && self.s[self.pos] != b'>' {
                    self.pos += 1;
                }
                let name = local_name(&String::from_utf8_lossy(&self.s[start..self.pos]));
                if self.pos < self.s.len() {
                    self.pos += 1;
                }
                return Some(Ok(Event::End { name }));
            }

            // Start tag.
            self.pos += 1;
            let name_start = self.pos;
            while self.pos < self.s.len() {
                let c = self.s[self.pos];
                if c.is_ascii_whitespace() || c == b'>' || c == b'/' {
                    break;
                }
                self.pos += 1;
            }
            let name = local_name(&String::from_utf8_lossy(&self.s[name_start..self.pos]));
            let mut attrs = Vec::new();

            loop {
                while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
                    self.pos += 1;
                }
                match self.peek(0) {
                    None => return Some(Err("unexpected end of input in start tag".into())),
                    Some(b'>') => {
                        self.pos += 1;
                        return Some(Ok(Event::Start {
                            name,
                            attrs,
                            self_closing: false,
                        }));
                    }
                    Some(b'/') => {
                        self.pos += 1;
                        if self.peek(0) == Some(b'>') {
                            self.pos += 1;
                        }
                        return Some(Ok(Event::Start {
                            name,
                            attrs,
                            self_closing: true,
                        }));
                    }
                    Some(_) => {}
                }

                let an_start = self.pos;
                while self.pos < self.s.len() {
                    let c = self.s[self.pos];
                    if c == b'=' || c.is_ascii_whitespace() || c == b'>' {
                        break;
                    }
                    self.pos += 1;
                }
                let an = String::from_utf8_lossy(&self.s[an_start..self.pos]).to_string();
                while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
                    self.pos += 1;
                }
                if self.peek(0) == Some(b'=') {
                    self.pos += 1;
                }
                while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
                    self.pos += 1;
                }
                let quote = self.peek(0);
                let value = match quote {
                    Some(q) if q == b'"' || q == b'\'' => {
                        self.pos += 1;
                        let v_start = self.pos;
                        while self.pos < self.s.len() && self.s[self.pos] != q {
                            self.pos += 1;
                        }
                        let v = String::from_utf8_lossy(&self.s[v_start..self.pos]).to_string();
                        if self.pos < self.s.len() {
                            self.pos += 1;
                        }
                        unescape(&v)
                    }
                    _ => String::new(),
                };
                if !an.is_empty() {
                    attrs.push((an, value));
                }
            }
        }
    }
}

fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

/// Parse a whole document into a synthetic `#document` root node.
pub fn parse_document(input: &str) -> Result<Node, String> {
    let mut p = Parser::new(input);
    let mut stack: Vec<Node> = vec![Node::new("#document")];

    while let Some(ev) = p.next_event() {
        match ev? {
            Event::Start {
                name,
                attrs,
                self_closing,
            } => {
                let mut node = Node::new(name);
                for (k, v) in attrs {
                    node.attrs.insert(k, v);
                }
                if self_closing {
                    stack
                        .last_mut()
                        .ok_or("parser stack underflow")?
                        .children
                        .push(node);
                } else {
                    stack.push(node);
                }
            }
            Event::End { .. } => {
                if stack.len() > 1 {
                    let node = stack.pop().ok_or("parser stack underflow")?;
                    stack
                        .last_mut()
                        .ok_or("parser stack underflow")?
                        .children
                        .push(node);
                }
            }
            Event::Text(t) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&t);
                }
            }
        }
    }

    Ok(stack.remove(0))
}

pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '&' {
            out.push(c);
            continue;
        }
        let rest = &s[i + 1..];
        let Some(end) = rest.find(';') else {
            out.push('&');
            continue;
        };
        let entity = &rest[..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            for _ in 0..=end {
                chars.next();
            }
        } else {
            out.push('&');
        }
    }
    out
}

pub fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_with_entities() {
        let doc = parse_document(
            r#"<?xml version="1.0"?><Project xmlns="http://x"><Name>A &amp; B</Name><Tasks><Task><UID>1</UID><Name><![CDATA[Thử <nghiệm>]]></Name></Task></Tasks></Project>"#,
        )
        .unwrap();
        let p = doc.child("Project").unwrap();
        assert_eq!(p.text_of("Name"), Some("A & B"));
        let t = p.child("Tasks").unwrap().child("Task").unwrap();
        assert_eq!(t.int_of("UID"), Some(1));
        assert_eq!(t.text_of("Name"), Some("Thử <nghiệm>"));
    }

    #[test]
    fn self_closing_and_attrs() {
        let doc = parse_document(r#"<a x="1" y='2'><b/></a>"#).unwrap();
        let a = doc.child("a").unwrap();
        assert_eq!(a.attr("x"), Some("1"));
        assert_eq!(a.attr("y"), Some("2"));
        assert!(a.child("b").is_some());
    }

    #[test]
    fn escapes_roundtrip() {
        let raw = r#"<a>"x" & 'y'</a>"#;
        let esc = escape_text(raw);
        assert!(!esc.contains('<'));
        assert_eq!(unescape("&#65;&#x42;"), "AB");
    }
}
