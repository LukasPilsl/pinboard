//! Minimal XML reader, enough for Eagle `.brd` files (no namespaces, no internal DTD subset).

#[derive(Debug, Default, Clone)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }

    pub fn num(&self, k: &str) -> Option<f64> {
        self.attr(k).and_then(|v| v.parse().ok())
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn kids<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn parse_tag(body: &str) -> (String, Vec<(String, String)>) {
    let body = body.trim();
    let name_end = body.find(|c: char| c.is_whitespace()).unwrap_or(body.len());
    let name = body[..name_end].to_string();
    let mut attrs = Vec::new();
    let mut rest = body[name_end..].trim_start();
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim().to_string();
        let after = rest[eq + 1..].trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(end) = after[1..].find(q) else { break };
        attrs.push((key, unescape(&after[1..1 + end])));
        rest = after[end + 2..].trim_start();
    }
    (name, attrs)
}

pub fn parse(src: &str) -> Result<Node, String> {
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut i = 0;
    let b = src.as_bytes();
    while i < b.len() {
        if b[i] != b'<' {
            let end = src[i..].find('<').map(|n| i + n).unwrap_or(b.len());
            let t = src[i..end].trim();
            if !t.is_empty() {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&unescape(t));
                }
            }
            i = end;
            continue;
        }
        if src[i..].starts_with("<!--") {
            i += src[i..].find("-->").ok_or("unterminated comment")? + 3;
            continue;
        }
        if src[i..].starts_with("<?") || src[i..].starts_with("<!") {
            i += src[i..].find('>').ok_or("unterminated declaration")? + 1;
            continue;
        }
        // Find the closing '>' outside quotes.
        let mut j = i + 1;
        let mut q: Option<u8> = None;
        while j < b.len() {
            match (q, b[j]) {
                (None, b'>') => break,
                (None, c @ (b'"' | b'\'')) => q = Some(c),
                (Some(c), d) if c == d => q = None,
                _ => {}
            }
            j += 1;
        }
        if j >= b.len() {
            return Err("unterminated tag".into());
        }
        let inner = &src[i + 1..j];
        i = j + 1;
        if let Some(name) = inner.strip_prefix('/') {
            let node = stack.pop().ok_or("unbalanced close")?;
            if node.name != name.trim() {
                return Err(format!("mismatched </{}> for <{}>", name.trim(), node.name));
            }
            stack
                .last_mut()
                .ok_or("unbalanced close")?
                .children
                .push(node);
        } else if let Some(open) = inner.strip_suffix('/') {
            let (name, attrs) = parse_tag(open);
            let node = Node {
                name,
                attrs,
                ..Node::default()
            };
            stack.last_mut().ok_or("no parent")?.children.push(node);
        } else {
            let (name, attrs) = parse_tag(inner);
            stack.push(Node {
                name,
                attrs,
                ..Node::default()
            });
        }
    }
    if stack.len() != 1 {
        return Err("unclosed element".into());
    }
    let mut root = stack.pop().unwrap_or_default();
    root.children.pop().ok_or_else(|| "empty document".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_and_text() {
        let n =
            parse("<?xml version=\"1.0\"?><a x=\"1\"><b y='a&amp;b'/><t>&gt;NAME</t></a>").unwrap();
        assert_eq!(n.name, "a");
        assert_eq!(n.num("x"), Some(1.0));
        assert_eq!(n.child("b").unwrap().attr("y"), Some("a&b"));
        assert_eq!(n.child("t").unwrap().text, ">NAME");
    }

    #[test]
    fn rejects_mismatch() {
        assert!(parse("<a><b></a></b>").is_err());
    }
}
