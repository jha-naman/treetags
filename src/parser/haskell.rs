//! Haskell definitions using Universal Ctags' constructor/function/module/type kinds.
//!
//! Universal Ctags' Haskell parser has no language-specific fields, scopes,
//! signatures, or end positions. Its common definition fields are emitted here.
use super::common::{
    cursor::{field_child, line_of, node_text},
    scope_walker::{walk_tree, WalkContext},
    tree_walker::{generate_tags_with_config, Context},
};
use super::TagKindConfig;
use crate::for_each_child;
use crate::tag::{ExtensionFields, Tag};
use tree_sitter::{Node, Parser as TsParser, TreeCursor};

pub(crate) const KIND_DEFAULTS: &[(&[&str], &str)] = &[
    (&["c", "constructor"], "c"),
    (&["f", "function"], "f"),
    (&["m", "module"], "m"),
    (&["t", "type"], "t"),
];

struct Walker<'a> {
    base: Context<'a>,
}

/// Find only the declared name in a prefix, infix, or parenthesized head.
/// Arguments, constraints, and right-hand sides are never searched for names.
/// Operator wrappers are unwrapped using the file's shared cursor.
fn head_name<'tree>(cursor: &mut TreeCursor<'tree>) -> Option<Node<'tree>> {
    let kind = cursor.node().kind();
    if matches!(
        kind,
        "variable" | "name" | "constructor" | "operator" | "constructor_operator" | "module"
    ) {
        return Some(cursor.node());
    }
    let mut name = None;
    for_each_child!(cursor, {
        let field = cursor.field_name();
        if field == Some("name")
            || (kind == "infix" && field == Some("operator"))
            || field == Some("parens")
            || (field.is_none()
                && (matches!(kind, "prefix_id" | "infix_id" | "parens" | "field_name")
                    || matches!(cursor.node().kind(), "infix" | "parens")))
        {
            name = head_name(cursor);
            if name.is_some() {
                break;
            }
        }
    });
    name
}

impl Walker<'_> {
    fn emit(&mut self, name: Node, kind: &'static str) {
        let text = node_text(name, self.base.source_code.as_bytes());
        if text.is_empty() || !self.base.tag_config.is_kind_enabled(kind) {
            return;
        }
        let config = &self.base.user_config.fields_config;
        let mut fields = ExtensionFields::new();
        if config.is_field_enabled("kind") {
            fields.insert("kind", kind);
        }
        if config.is_field_enabled("line") {
            fields.insert("line", line_of(name).to_string());
        }
        if config.is_field_enabled("language") {
            fields.insert("language", "Haskell");
        }
        if config.is_field_enabled("roles") {
            fields.insert("roles", "def");
        }
        self.base.tags.push(Tag {
            name: text.to_owned(),
            file_name: self.base.file_name.clone(),
            address: Tag::address_from_line(
                self.base
                    .lines
                    .get(line_of(name) as usize - 1)
                    .copied()
                    .unwrap_or(b""),
            ),
            kind: Some(kind.into()),
            extension_fields: (!fields.is_empty()).then_some(fields),
        });
    }

    fn head(&mut self, cursor: &mut TreeCursor, kind: &'static str) {
        if let Some(name) = head_name(cursor) {
            self.emit(name, kind);
        }
    }

    /// Signatures and record declarations can bind several names at once.
    fn names(&mut self, cursor: &mut TreeCursor, kind: &'static str) {
        for_each_child!(cursor, {
            match cursor.field_name() {
                Some("name") => self.head(cursor, kind),
                Some("names") => self.names(cursor, kind),
                _ => {}
            }
        });
    }
}

impl WalkContext for Walker<'_> {
    fn process_node(&mut self, cursor: &mut TreeCursor) -> bool {
        let node = cursor.node();
        match node.kind() {
            "header" => {
                if let Some(name) = field_child(cursor, "module") {
                    self.emit(name, "m");
                }
            }
            "data_type" | "newtype" | "type_synonym" | "type_family" | "data_family" | "class" => {
                self.head(cursor, "t");
            }
            "data_constructor" => {
                for_each_child!(cursor, {
                    if cursor.field_name() == Some("constructor") {
                        self.head(cursor, "c");
                        break;
                    }
                });
            }
            "newtype_constructor" => self.head(cursor, "c"),
            "gadt_constructor" => self.names(cursor, "c"),
            // Record selectors are functions, not constructor tags. Expression
            // record updates and patterns use different grammar node kinds.
            "field" => self.names(cursor, "f"),
            "function" | "bind" => {
                if node.parent().is_some_and(|parent| {
                    matches!(
                        parent.kind(),
                        "declarations" | "class_declarations" | "instance_declarations"
                    )
                }) {
                    self.head(cursor, "f");
                }
            }
            // Top-level type signatures are not definitions in Universal Ctags.
            // Class methods may have only a signature, so include those names.
            "signature" => {
                if node
                    .parent()
                    .is_some_and(|parent| parent.kind() == "class_declarations")
                {
                    self.names(cursor, "f");
                }
            }
            _ => {}
        }
        false
    }

    fn pop_scope(&mut self) {}
}

pub(crate) fn generate(
    parser: &mut TsParser,
    language: tree_sitter::Language,
    source: &[u8],
    path: &str,
    kinds: &TagKindConfig,
    config: &crate::config::Config,
) -> Option<Vec<Tag>> {
    generate_tags_with_config(
        parser,
        language,
        source,
        path,
        |source_code, lines, cursor, tags| {
            let mut walker = Walker {
                base: Context {
                    source_code,
                    lines,
                    file_name: path.into(),
                    tags,
                    tag_config: kinds,
                    user_config: config,
                },
            };
            walk_tree(cursor, &mut walker);
        },
    )
}
