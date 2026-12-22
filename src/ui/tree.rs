//! Bulleted lists of repositories, optional groups and items (`jef merged`, `jef sync`,
//! `jef stash list`):
//!
//! ```text
//! alpha (3)
//!   local (2)
//!     - feature/a (note)
//!       detail line
//!   remote (1)
//!     - origin/feature/b
//! ```

use crate::ui::color::{self, Style, CYAN, GREEN, MAGENTA};

/// One bullet item.
#[derive(Debug, Clone, Default)]
pub struct Item {
    /// The item text (cyan).
    pub text: String,
    /// Text after the item, already styled by the caller (e.g. " (checked out, kept)").
    pub note: String,
    /// Indented lines under the item (plain).
    pub details: Vec<String>,
}

impl Item {
    /// An item with no note or details.
    pub fn new(text: impl Into<String>) -> Self {
        Item {
            text: text.into(),
            ..Item::default()
        }
    }

    /// Add a note after the text.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    /// Add a detail line.
    pub fn detail(mut self, line: impl Into<String>) -> Self {
        self.details.push(line.into());
        self
    }
}

/// Items under an optional heading such as "local (2)".
#[derive(Debug, Clone, Default)]
pub struct Group {
    /// The heading without the count (magenta); `None` puts the items right under the repository.
    pub label: Option<String>,
    pub items: Vec<Item>,
    /// The count after the heading; `None` counts the items. A count of 0 is not shown.
    pub count: Option<usize>,
}

/// A repository and its groups.
#[derive(Debug, Clone, Default)]
pub struct Node {
    /// The repository name (green).
    pub name: String,
    /// Shown as " (N)" after the name when set.
    pub count: Option<usize>,
    pub groups: Vec<Group>,
}

impl Node {
    /// A node whose count is the number of items in all its groups.
    pub fn counted(name: impl Into<String>, groups: Vec<Group>) -> Self {
        let count = groups.iter().map(|g| g.items.len()).sum();
        Node {
            name: name.into(),
            count: Some(count),
            groups,
        }
    }

    /// The node as lines, each prefixed with `indent`, coloured when colour is on.
    pub fn render(&self, indent: &str) -> String {
        self.render_with(indent, color::enabled())
    }

    /// The node with colour explicitly on or off.
    pub fn render_with(&self, indent: &str, color: bool) -> String {
        let paint = |style: Style, text: &str| color::paint_if(color, style, text);
        let count = self.count.map(|n| format!(" ({n})")).unwrap_or_default();
        let mut out = format!(
            "{indent}{}\n",
            paint(GREEN, &format!("{}{count}", self.name))
        );
        for group in &self.groups {
            let mut item_indent = format!("{indent}  ");
            if let Some(label) = &group.label {
                let heading = match group.count.unwrap_or(group.items.len()) {
                    0 => label.clone(),
                    n => format!("{label} ({n})"),
                };
                out.push_str(&format!("{indent}  {}\n", paint(MAGENTA, &heading)));
                item_indent.push_str("  ");
            }
            for item in &group.items {
                out.push_str(&format!(
                    "{item_indent}- {}{}\n",
                    paint(CYAN, &item.text),
                    item.note
                ));
                for line in &item.details {
                    out.push_str(&format!("{item_indent}  {line}\n"));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_tree() {
        let node = Node::counted(
            "alpha",
            vec![
                Group {
                    label: Some("local".into()),
                    count: None,
                    items: vec![
                        Item::new("a").note(" (kept)").detail("abc123"),
                        Item::new("b"),
                    ],
                },
                Group {
                    label: Some("remote".into()),
                    items: vec![Item::new("origin/c")],
                    count: None,
                },
            ],
        );
        assert_eq!(
            node.render_with("", false),
            "alpha (3)\n  local (2)\n    - a (kept)\n      abc123\n    - b\n  remote (1)\n    - origin/c\n"
        );
    }

    #[test]
    fn flat_tree_with_indent_and_colour() {
        let node = Node {
            name: "beta".into(),
            count: Some(1),
            groups: vec![Group {
                label: None,
                items: vec![Item::new("stash@{0}").note(" wip")],
                count: None,
            }],
        };
        assert_eq!(
            node.render_with("  ", false),
            "  beta (1)\n    - stash@{0} wip\n"
        );
        assert_eq!(
            node.render_with("", true),
            "\x1b[32mbeta (1)\x1b[0m\n  - \x1b[36mstash@{0}\x1b[0m wip\n"
        );
    }
}
