//! An XML part that can be changed in one place and written back with every other byte as it was. The checks read a
//! part with [`crate::dom`], which is lenient and forgets how things were written; a repair needs the opposite.

#[derive(Debug, Clone)]
enum Kind {
    Root,
    /// The start and end tags as they were written; an empty `close` is an element written as one tag (`<w:b/>`).
    Element { name: String, open: String, close: String },
    /// Anything else, as it was written: text, comments, the XML declaration.
    Raw(String),
}

#[derive(Debug, Clone)]
struct Node {
    kind: Kind,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// Nodes keep their numbers when others are added or taken out.
#[derive(Debug, Clone)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
}

pub(crate) fn escape(s: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' | '\t' | '\r' if attribute => out.push(' '),
            // XML 1.0 has no other control characters.
            c if c < ' ' && !matches!(c, '\n' | '\t' | '\r') => {}
            '\u{FFFE}' | '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// Where a tag that starts at `from` ends (past its `>`), looking over quoted values.
fn tag_end(s: &str, from: usize) -> Option<usize> {
    let mut quote = None;
    for (i, b) in s.as_bytes()[from..].iter().enumerate() {
        match (quote, b) {
            (Some(q), b) if q == *b => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(*b),
            (None, b'>') => return Some(from + i + 1),
            _ => {}
        }
    }
    None
}

/// Each attribute of a start tag as it is written: where it starts (with the space before it), its name, and where its
/// value is.
fn attributes(open: &str) -> Vec<(usize, &str, std::ops::Range<usize>)> {
    let b = open.as_bytes();
    let mut out = Vec::new();
    let mut i = 1;
    while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'>' | b'/') {
        i += 1;
    }
    loop {
        let start = i;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let name = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        if i == name {
            return out;
        }
        let name = &open[name..i];
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'=') {
            i += 1;
        }
        let Some(q) = b.get(i).copied().filter(|q| matches!(q, b'"' | b'\'')) else { return out };
        let Some(len) = b[i + 1..].iter().position(|x| *x == q) else { return out };
        out.push((start, name, i + 1..i + 1 + len));
        i += len + 2;
    }
}

impl Tree {
    pub(crate) fn parse(src: &str) -> Result<Tree, String> {
        let mut t = Tree { nodes: vec![Node { kind: Kind::Root, parent: None, children: Vec::new() }] };
        t.read(src, 0)?;
        Ok(t)
    }

    /// Reads `src` into `top`, after what is there, and gives the new children.
    fn read(&mut self, src: &str, top: usize) -> Result<Vec<usize>, String> {
        let before = self.nodes[top].children.len();
        let mut cur = top;
        let mut i = 0;
        while i < src.len() {
            let rest = &src[i..];
            let special = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")].iter().find(|(s, _)| rest.starts_with(s)).map(|(_, e)| *e);
            if let Some(end) = special {
                let len = rest.find(end).ok_or("a comment or an instruction does not end")? + end.len();
                self.push(cur, Kind::Raw(rest[..len].to_string()));
                i += len;
            } else if rest.starts_with("<!") {
                return Err("it has a document type, which Word files do not".into());
            } else if rest.starts_with("</") {
                let end = tag_end(src, i).ok_or("a tag does not end")?;
                let name = src[i + 2..end - 1].trim_end();
                match &mut self.nodes[cur].kind {
                    Kind::Element { name: n, close, .. } if n == name && cur != top => *close = src[i..end].to_string(),
                    _ => return Err(format!("</{name}> closes nothing")),
                }
                cur = self.nodes[cur].parent.unwrap_or(top);
                i = end;
            } else if rest.starts_with('<') {
                let end = tag_end(src, i).ok_or("a tag does not end")?;
                let open = &src[i..end];
                let name: String = open[1..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '>' | '/')).collect();
                if name.is_empty() {
                    return Err("a tag has no name".into());
                }
                let n = self.push(cur, Kind::Element { name, open: open.to_string(), close: String::new() });
                if !open.ends_with("/>") {
                    cur = n;
                }
                i = end;
            } else {
                let len = rest.find('<').unwrap_or(rest.len());
                self.push(cur, Kind::Raw(rest[..len].to_string()));
                i += len;
            }
        }
        if cur != top {
            return Err(format!("<{}> does not end", self.name(cur)));
        }
        Ok(self.nodes[top].children[before..].to_vec())
    }

    fn push(&mut self, parent: usize, kind: Kind) -> usize {
        self.nodes.push(Node { kind, parent: Some(parent), children: Vec::new() });
        let n = self.nodes.len() - 1;
        self.nodes[parent].children.push(n);
        n
    }

    pub(crate) fn write(&self) -> String {
        self.written(0)
    }

    /// An element as it is written, with all that is in it.
    pub(crate) fn written(&self, n: usize) -> String {
        let mut out = String::new();
        // What is still to write, last first: a node, or the end of one.
        let mut todo = vec![(n, false)];
        while let Some((n, end)) = todo.pop() {
            match &self.nodes[n].kind {
                Kind::Element { close, .. } if end => out.push_str(close),
                Kind::Raw(s) => out.push_str(s),
                kind => {
                    if let Kind::Element { open, .. } = kind {
                        out.push_str(open);
                        todo.push((n, true));
                    }
                    todo.extend(self.nodes[n].children.iter().rev().map(|&c| (c, false)));
                }
            }
        }
        out
    }

    /// An element's name as written, with its prefix; empty for anything else.
    pub(crate) fn name(&self, n: usize) -> &str {
        match &self.nodes[n].kind {
            Kind::Element { name, .. } => name,
            _ => "",
        }
    }

    pub(crate) fn root(&self) -> usize {
        self.kids(0).next().unwrap_or(0)
    }

    pub(crate) fn parent(&self, n: usize) -> Option<usize> {
        self.nodes[n].parent
    }

    /// The elements directly in `n`.
    pub(crate) fn kids(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        self.nodes[n].children.iter().copied().filter(|&c| matches!(self.nodes[c].kind, Kind::Element { .. }))
    }

    pub(crate) fn child(&self, n: usize, name: &str) -> Option<usize> {
        self.kids(n).find(|&c| self.name(c) == name)
    }

    /// The elements in `n`, at any depth, in the order they are written.
    pub(crate) fn within(&self, n: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut todo: Vec<usize> = self.kids(n).collect();
        todo.reverse();
        while let Some(x) = todo.pop() {
            out.push(x);
            let at = todo.len();
            todo.extend(self.kids(x));
            todo[at..].reverse();
        }
        out
    }

    pub(crate) fn all(&self, name: &str) -> Vec<usize> {
        self.within(0).into_iter().filter(|&n| self.name(n) == name).collect()
    }

    /// Whether `n` is still in the part: a repair before this one may have taken it out.
    pub(crate) fn here(&self, mut n: usize) -> bool {
        while let Some(p) = self.nodes[n].parent {
            n = p;
        }
        n == 0
    }

    /// The text directly in an element.
    pub(crate) fn text(&self, n: usize) -> String {
        let raw = self.nodes[n].children.iter().filter_map(|&c| match &self.nodes[c].kind {
            Kind::Raw(s) if !s.starts_with("<!--") && !s.starts_with("<?") => Some(match s.strip_prefix("<![CDATA[") {
                Some(data) => data.trim_end_matches("]]>").to_string(),
                None => crate::dom::decode(s),
            }),
            _ => None,
        });
        raw.collect()
    }

    pub(crate) fn set_text(&mut self, n: usize, text: &str) {
        for c in std::mem::take(&mut self.nodes[n].children) {
            self.nodes[c].parent = None;
        }
        self.unfold(n);
        self.push(n, Kind::Raw(escape(text, false)));
    }

    pub(crate) fn attr(&self, n: usize, name: &str) -> Option<String> {
        let Kind::Element { open, .. } = &self.nodes[n].kind else { return None };
        attributes(open).into_iter().find(|a| a.1 == name).map(|a| crate::dom::decode(&open[a.2]))
    }

    pub(crate) fn set_attr(&mut self, n: usize, name: &str, value: &str) {
        let Kind::Element { open, .. } = &mut self.nodes[n].kind else { return };
        let value = escape(value, true);
        let old = attributes(open).into_iter().find(|a| a.1 == name).map(|a| a.2);
        match old {
            Some(r) => {
                // The value may stand in single quotes.
                let value = value.replace('\'', "&apos;");
                open.replace_range(r, &value);
            }
            None => {
                let at = open.len() - if open.ends_with("/>") { 2 } else { 1 };
                let at = open[..at].trim_end().len();
                open.insert_str(at, &format!(" {name}=\"{value}\""));
            }
        }
    }

    pub(crate) fn drop_attr(&mut self, n: usize, name: &str) {
        let Kind::Element { open, .. } = &mut self.nodes[n].kind else { return };
        let old = attributes(open).into_iter().find(|a| a.1 == name).map(|a| a.0..a.2.end + 1);
        if let Some(r) = old {
            open.replace_range(r, "");
        }
    }

    pub(crate) fn attr_names(&self, n: usize) -> Vec<String> {
        let Kind::Element { open, .. } = &self.nodes[n].kind else { return Vec::new() };
        attributes(open).into_iter().map(|a| a.1.to_string()).collect()
    }

    pub(crate) fn rename(&mut self, n: usize, to: &str) {
        let Kind::Element { name, open, close } = &mut self.nodes[n].kind else { return };
        open.replace_range(1..1 + name.len(), to);
        if !close.is_empty() {
            *close = format!("</{to}>");
        }
        *name = to.to_string();
    }

    /// Writes an element of one tag as two, so that something can go in it.
    fn unfold(&mut self, n: usize) {
        if let Kind::Element { name, open, close } = &mut self.nodes[n].kind {
            if close.is_empty() {
                open.truncate(open.len() - 2);
                open.push('>');
                *close = format!("</{name}>");
            }
        }
    }

    /// Takes a node out, with all that is in it.
    pub(crate) fn remove(&mut self, n: usize) {
        if let Some(p) = self.nodes[n].parent.take() {
            self.nodes[p].children.retain(|&c| c != n);
        }
    }

    fn place(&self, n: usize) -> Option<(usize, usize)> {
        let p = self.nodes[n].parent?;
        Some((p, self.nodes[p].children.iter().position(|&c| c == n)?))
    }

    /// Puts new XML in `parent`, before the child `before` or at the end, and gives the first new element.
    pub(crate) fn insert(&mut self, parent: usize, before: Option<usize>, xml: &str) -> usize {
        self.unfold(parent);
        let new = self.read(xml, parent).expect("the repairs write whole elements");
        if let Some((p, _)) = before.and_then(|b| self.place(b)).filter(|(p, _)| *p == parent) {
            let len = self.nodes[p].children.len();
            self.nodes[p].children.truncate(len - new.len());
            let i = self.place(before.unwrap()).unwrap().1;
            self.nodes[p].children.splice(i..i, new.iter().copied());
        }
        new.into_iter().find(|&n| matches!(self.nodes[n].kind, Kind::Element { .. })).unwrap_or(parent)
    }

    /// Moves a node to just before `next`.
    pub(crate) fn move_before(&mut self, n: usize, next: usize) {
        self.remove(n);
        if let Some((p, i)) = self.place(next) {
            self.nodes[p].children.insert(i, n);
            self.nodes[n].parent = Some(p);
        }
    }

    /// The child `name` of `parent`, made in its place when it is not there: `order` is the order its schema asks for.
    /// A name that is not in `order` counts as coming last.
    pub(crate) fn ensure(&mut self, parent: usize, name: &str, order: &[&str]) -> usize {
        if let Some(c) = self.child(parent, name) {
            return c;
        }
        let rank = |n: &str| order.iter().position(|o| *o == n).unwrap_or(order.len());
        let mine = rank(name);
        let next = self.kids(parent).find(|&c| rank(self.name(c)) > mine);
        self.insert(parent, next, &format!("<{name}/>"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "\r\n<?xml version='1.0'?><w:a x = '1'  y=\"a&amp;b > c\"><!-- <w:no> --><w:b/>text &#233;<w:b ></w:b ><![CDATA[<raw>]]></w:a>\n";

    #[test]
    fn what_is_not_changed_is_written_as_it_was() {
        let t = Tree::parse(DOC).unwrap();
        assert_eq!(t.write(), DOC);
        assert_eq!(t.text(t.root()), "text é<raw>");
        assert_eq!(t.attr(t.root(), "y").as_deref(), Some("a&b > c"));
        for bad in ["<a>", "</a>", "<a></b>", "<a", "<!DOCTYPE a><a/>"] {
            assert!(Tree::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn one_change_touches_one_place() {
        let mut t = Tree::parse(DOC).unwrap();
        let a = t.root();
        t.set_attr(a, "x", "it's");
        assert_eq!(t.write(), DOC.replace("'1'  y", "'it&apos;s'  y"));
        t.drop_attr(a, "x");
        assert_eq!(t.write(), DOC.replace(" x = '1'", ""));
        let b = t.kids(a).next().unwrap();
        t.set_attr(b, "w:val", "<\"&");
        t.insert(b, None, "<w:c/>");
        assert!(t.write().contains("<w:b w:val=\"&lt;&quot;&amp;\"><w:c/></w:b>text"));
        t.remove(b);
        assert!(!t.here(b));
        assert!(t.write().contains("<!-- <w:no> -->text"));
    }

    #[test]
    fn new_children_go_where_the_schema_wants_them() {
        let mut t = Tree::parse("<p><one/><three/></p>").unwrap();
        let p = t.root();
        let order = ["one", "two", "three", "four"];
        t.ensure(p, "two", &order);
        t.ensure(p, "four", &order);
        t.ensure(p, "one", &order);
        assert_eq!(t.write(), "<p><one/><two/><three/><four/></p>");
        let (one, four) = (t.child(p, "one").unwrap(), t.child(p, "four").unwrap());
        t.move_before(four, one);
        t.rename(four, "zero");
        assert_eq!(t.write(), "<p><zero/><one/><two/><three/></p>");
    }
}
