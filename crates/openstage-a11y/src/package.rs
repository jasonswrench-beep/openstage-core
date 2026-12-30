//! The parts of an Office file while it is being repaired: what a Word file and a presentation have in common.

use crate::ooxml::rel_target;
use crate::tree::{escape, Tree};
use crate::zip::Zip;
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Outcome<T> = Result<T, String>;

pub(crate) struct Package<'a> {
    bytes: &'a [u8],
    pub(crate) zip: Zip<'a>,
    /// The parts that have been opened to be changed.
    pub(crate) parts: BTreeMap<String, Tree>,
    changed: BTreeSet<String>,
}

impl<'a> Package<'a> {
    pub(crate) fn open(bytes: &'a [u8]) -> Result<Package<'a>, Error> {
        let zip = Zip::open(bytes).map_err(Error::Damaged)?;
        if zip.names().iter().any(|n| n.starts_with("_xmlsignatures/")) {
            return Err(Error::Unsupported("it has a digital signature, which a repair would break; ask its signer for a copy without one".into()));
        }
        Ok(Package { bytes, zip, parts: BTreeMap::new(), changed: BTreeSet::new() })
    }

    /// Writes the title in the file's properties. `program` is where a person can do it instead.
    pub(crate) fn set_title(&mut self, title: &str, program: &str) -> Outcome<()> {
        let path = "docProps/core.xml";
        if !self.zip.has(path) && !self.parts.contains_key(path) {
            if rel_target(&self.zip, "_rels/.rels", "", "/core-properties").is_some() {
                return Err(format!("Its properties are kept in an unusual place; write the title in {program}."));
            }
            let xml = "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"></cp:coreProperties>";
            self.add_part(path, xml, "application/vnd.openxmlformats-package.core-properties+xml", "_rels/.rels", path, "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties")?;
        }
        let t = self.part_to_change(path)?;
        let root = t.root();
        let n = match t.child(root, "dc:title") {
            Some(n) => n,
            None if t.attr(root, "xmlns:dc").is_some() => t.insert(root, None, "<dc:title/>"),
            None => t.insert(root, None, "<dc:title xmlns:dc=\"http://purl.org/dc/elements/1.1/\"/>"),
        };
        t.set_text(n, title);
        Ok(())
    }

    /// Another part, read so that it can be changed.
    pub(crate) fn part_to_change(&mut self, path: &str) -> Outcome<&mut Tree> {
        if !self.parts.contains_key(path) {
            let t = part(&self.zip, path)?;
            self.parts.insert(path.to_string(), t);
        }
        self.changed.insert(path.to_string());
        Ok(self.parts.get_mut(path).expect("it was just put there"))
    }

    /// Adds a part, with its kind and a relationship to it.
    pub(crate) fn add_part(&mut self, path: &str, xml: &str, kind: &str, rels: &str, target: &str, relation: &str) -> Outcome<()> {
        let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
        if !self.zip.has(rels) && !self.parts.contains_key(rels) {
            self.parts.insert(rels.to_string(), Tree::parse(&format!("{head}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>"))?);
        }
        let t = self.part_to_change("[Content_Types].xml")?;
        // A prefix on the list's own name would be needed on what is put in it.
        if t.name(t.root()) != "Types" {
            return Err("Its list of parts is written in an unusual way.".into());
        }
        let name = format!("/{path}");
        if !t.all("Override").into_iter().any(|o| t.attr(o, "PartName").map_or(false, |p| p.eq_ignore_ascii_case(&name))) {
            t.insert(t.root(), None, &format!("<Override PartName=\"{}\" ContentType=\"{kind}\"/>", escape(&name, true)));
        }
        let t = self.part_to_change(rels)?;
        if t.name(t.root()) != "Relationships" {
            return Err("Its list of relationships is written in an unusual way.".into());
        }
        let ids: BTreeSet<String> = t.all("Relationship").into_iter().filter_map(|r| t.attr(r, "Id")).collect();
        let id = (1..).map(|i| format!("rIdA11y{i}")).find(|i| !ids.contains(i)).expect("there is always another number");
        t.insert(t.root(), None, &format!("<Relationship Id=\"{id}\" Type=\"{relation}\" Target=\"{target}\"/>"));
        self.parts.insert(path.to_string(), Tree::parse(&format!("{head}{xml}"))?);
        self.changed.insert(path.to_string());
        Ok(())
    }

    /// The new file, with `more` when a part is kept apart. A part whose text did not change keeps its packed bytes.
    pub(crate) fn write(&self, more: Option<(&str, &Tree)>) -> Outcome<Vec<u8>> {
        let mut out = BTreeMap::new();
        let parts = self.changed.iter().filter_map(|p| Some((p.as_str(), self.parts.get(p)?))).chain(more);
        for (path, tree) in parts {
            let new = tree.write();
            let old = self.zip.read(path).unwrap_or_default();
            // The mark some programs put at the start of a file, left as it was.
            let mark: &[u8] = if old.starts_with(b"\xEF\xBB\xBF") { b"\xEF\xBB\xBF" } else { b"" };
            let new = [mark, new.as_bytes()].concat();
            if new != old {
                out.insert(path.to_string(), new);
            }
        }
        if out.is_empty() { Ok(self.bytes.to_vec()) } else { self.zip.with_changed(&out) }
    }
}

/// A part as a tree. Only UTF-8 is changed, which is what Office writes.
pub(crate) fn part(zip: &Zip, path: &str) -> Outcome<Tree> {
    let bytes = zip.read(path)?;
    let text = std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).map_err(|_| format!("{path} is not written in UTF-8"))?;
    Tree::parse(text).map_err(|e| format!("{path} is not well formed: {e}"))
}
