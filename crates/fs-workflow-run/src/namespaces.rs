//! Pattern: Value Object (data read once) – the namespaces a `call` may name, from `data/call-namespaces.txt`.

/// How a namespace is served.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// A module command, sent over the caller's link.
    Command,
    /// An operator that decides yes, no or open.
    Operator,
}

/// One namespace of the data file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Namespace {
    /// The name as a `call` writes it after the `@`.
    pub key: &'static str,
    /// How it is served.
    pub sort: Sort,
}

const DATA: &str = include_str!("../data/call-namespaces.txt");

/// The namespaces of the data file, in file order.
///
/// # Panics
/// Never in a built crate: the data file ships with the crate and a test reads it.
#[must_use]
pub fn namespaces() -> Vec<Namespace> {
    DATA.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let (key, sort) = line.split_once(' ').expect("`<namespace> <sort>`");
            let sort = match sort.trim() {
                "command" => Sort::Command,
                "operator" => Sort::Operator,
                other => panic!("unknown sort `{other}` in call-namespaces.txt"),
            };
            Namespace { key, sort }
        })
        .collect()
}
