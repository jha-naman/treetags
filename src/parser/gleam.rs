//! Gleam tag generation using the downloaded tree-sitter WASM grammar.
use super::common::{
    cursor::{field_child, line_of, node_text},
    scope::{ScopeKey, ScopeStack},
    scope_walker::{walk_tree, WalkContext},
    tree_walker::{generate_tags_with_config, Context},
};
use super::TagKindConfig;
use crate::for_each_child;
use crate::tag::{ExtensionFields, Tag};
use tree_sitter::{Node, Parser as TsParser, TreeCursor};

pub(crate) const LANG_NAME: &str = "gleam";
pub(crate) const LANG_EXTENSIONS: &[&str] = &["gleam"];

pub(crate) const KIND_DEFAULTS: &[(&[&str], &str)] = &[
    (&["C", "constant"], "C"),
    (&["T", "typealias"], "T"),
    (&["c", "constructor"], "c"),
    (&["f", "function"], "f"),
    (&["m", "field"], "m"),
    (&["t", "type"], "t"),
];

pub(crate) const KIND_OPTIONALS: &[(&[&str], &str)] =
    &[(&["l", "local"], "l"), (&["z", "parameter"], "z")];

/// Standard ctags fields first, then Gleam scope/type fields in deterministic order.
const FIELD_ORDER: &[&str] = &[
    "kind",
    "line",
    "end",
    "access",
    "constructor",
    "function",
    "language",
    "roles",
    "signature",
    "type",
    "typeref",
];

#[derive(Clone, Copy, PartialEq)]
enum ScopeKind {
    Type,
    Constructor,
    Function,
}

impl ScopeKey for ScopeKind {
    fn key(self) -> &'static str {
        match self {
            ScopeKind::Type => "type",
            ScopeKind::Constructor => "constructor",
            ScopeKind::Function => "function",
        }
    }
}

struct GleamWalker<'src> {
    base: Context<'src>,
    scopes: ScopeStack<ScopeKind>,
}

impl WalkContext for GleamWalker<'_> {
    fn process_node(&mut self, cursor: &mut TreeCursor) -> bool {
        process_node_inner(self.base.source_code.as_bytes(), cursor, self)
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }
}

fn normalize_ws(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(",)", ")")
}

fn add_field(fields: &mut ExtensionFields, key: &'static str, value: Option<String>) {
    if let Some(value) = value {
        if !value.is_empty() {
            fields.insert(key, value);
        }
    }
}

fn add_end_line(fields: &mut ExtensionFields, node: Node) {
    fields.insert("end", (node.end_position().row + 1).to_string());
}

fn access_of(cursor: &mut TreeCursor) -> &'static str {
    let mut public = false;
    for_each_child!(cursor, {
        if cursor.node().kind() == "visibility_modifier" {
            public = true;
            break;
        }
    });
    if public {
        "public"
    } else {
        "private"
    }
}

fn type_name_node<'tree>(cursor: &mut TreeCursor<'tree>) -> Option<Node<'tree>> {
    let mut found = None;
    for_each_child!(cursor, {
        if cursor.node().kind() == "type_name" {
            found = field_child(cursor, "name");
            break;
        }
    });
    found
}

fn type_alias_target<'tree>(cursor: &mut TreeCursor<'tree>) -> Option<Node<'tree>> {
    let mut after_name = false;
    let mut target = None;
    for_each_child!(cursor, {
        let child = cursor.node();
        if child.kind() == "type_name" {
            after_name = true;
        } else if after_name && child.is_named() {
            target = Some(child);
            break;
        }
    });
    target
}

fn typeref_of(node: Option<Node>, source: &[u8]) -> Option<String> {
    let node = node?;
    let text = normalize_ws(node_text(node, source));
    (!text.is_empty()).then(|| format!("typename:{text}"))
}

fn emit_tag(
    w: &mut GleamWalker,
    name: String,
    line: u32,
    kind: &'static str,
    extra_fields: impl FnOnce(&mut ExtensionFields),
) {
    if name.is_empty() || name == "_" || !w.base.tag_config.is_kind_enabled(kind) {
        return;
    }
    let mut fields = ExtensionFields::new();
    fields.insert("kind", kind);
    fields.insert("line", line.to_string());
    fields.insert("language", "Gleam");
    fields.insert("roles", "def");
    if let Some((key, value)) = w.scopes.current_field() {
        fields.insert(key, value.to_owned());
    }
    extra_fields(&mut fields);

    let mut raw: Vec<_> = fields.into_iter().collect();
    let mut enabled_fields = ExtensionFields::new();
    for &key in FIELD_ORDER {
        let Some(pos) = raw.iter().position(|(k, _)| k.as_ref() == key) else {
            continue;
        };
        let enabled = match key {
            "kind" | "line" | "end" | "access" | "language" | "roles" | "signature" | "typeref" => {
                w.base.user_config.fields_config.is_field_enabled(key)
            }
            "constructor" | "function" | "type" => {
                w.base.user_config.fields_config.is_field_enabled("scope")
                    || w.base.user_config.extras_config.qualified
            }
            _ => true,
        };
        let (key, value) = raw.swap_remove(pos);
        if enabled {
            enabled_fields.insert(key, value);
        }
    }
    debug_assert!(
        raw.is_empty(),
        "gleam emit_tag: field(s) missing from FIELD_ORDER: {raw:?}"
    );
    w.base.tags.push(Tag {
        name,
        file_name: w.base.file_name.clone(),
        address: Tag::address_from_line(
            w.base
                .lines
                .get(line.saturating_sub(1) as usize)
                .copied()
                .unwrap_or(b""),
        ),
        kind: Some(kind.into()),
        extension_fields: (!enabled_fields.is_empty()).then_some(enabled_fields),
    });
}

fn emit_function(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) -> bool {
    let node = cursor.node();
    let Some(name_node) = field_child(cursor, "name") else {
        return false;
    };
    let name = node_text(name_node, source).to_owned();
    let line = line_of(name_node);
    let access = access_of(cursor);
    let signature = field_child(cursor, "parameters").map(|n| normalize_ws(node_text(n, source)));
    let typeref = typeref_of(field_child(cursor, "return_type"), source);

    emit_tag(w, name.clone(), line, "f", |fields| {
        add_end_line(fields, node);
        fields.insert("access", access);
        add_field(fields, "signature", signature);
        add_field(fields, "typeref", typeref);
    });
    w.scopes.push(ScopeKind::Function, &name);
    true
}

fn emit_constant(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) {
    let node = cursor.node();
    let Some(name_node) = field_child(cursor, "name") else {
        return;
    };
    let name = node_text(name_node, source).to_owned();
    let line = line_of(name_node);
    let access = access_of(cursor);
    let typeref = typeref_of(field_child(cursor, "type"), source);

    emit_tag(w, name, line, "C", |fields| {
        add_end_line(fields, node);
        fields.insert("access", access);
        add_field(fields, "typeref", typeref);
    });
}

fn emit_type_definition(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) -> bool {
    let node = cursor.node();
    let Some(name_node) = type_name_node(cursor) else {
        return false;
    };
    let name = node_text(name_node, source).to_owned();
    let line = line_of(name_node);
    let access = access_of(cursor);

    emit_tag(w, name.clone(), line, "t", |fields| {
        add_end_line(fields, node);
        fields.insert("access", access);
    });
    w.scopes.push(ScopeKind::Type, &name);
    true
}

fn emit_external_type(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) {
    let node = cursor.node();
    let Some(name_node) = type_name_node(cursor) else {
        return;
    };
    let name = node_text(name_node, source).to_owned();
    let line = line_of(name_node);
    let access = access_of(cursor);

    emit_tag(w, name, line, "t", |fields| {
        add_end_line(fields, node);
        fields.insert("access", access);
    });
}

fn emit_type_alias(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) {
    let node = cursor.node();
    let Some(name_node) = type_name_node(cursor) else {
        return;
    };
    let name = node_text(name_node, source).to_owned();
    let line = line_of(name_node);
    let access = access_of(cursor);
    let typeref = typeref_of(type_alias_target(cursor), source);

    emit_tag(w, name, line, "T", |fields| {
        add_end_line(fields, node);
        fields.insert("access", access);
        add_field(fields, "typeref", typeref);
    });
}

fn emit_data_constructor(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) -> bool {
    let node = cursor.node();
    let Some(name_node) = field_child(cursor, "name") else {
        return false;
    };
    let name = node_text(name_node, source).to_owned();
    let line = line_of(name_node);
    let signature = field_child(cursor, "arguments").map(|n| normalize_ws(node_text(n, source)));

    emit_tag(w, name.clone(), line, "c", |fields| {
        add_end_line(fields, node);
        add_field(fields, "signature", signature);
    });
    w.scopes.push(ScopeKind::Constructor, &name);
    true
}

fn emit_data_constructor_field(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) {
    let Some(label_node) = field_child(cursor, "label") else {
        return;
    };
    let name = node_text(label_node, source).to_owned();
    let line = line_of(label_node);
    let typeref = typeref_of(field_child(cursor, "value"), source);

    emit_tag(w, name, line, "m", |fields| {
        add_field(fields, "typeref", typeref);
    });
}

fn emit_parameter(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) {
    if !w.base.tag_config.is_kind_enabled("z") {
        return;
    }
    let node = cursor.node();
    let belongs_to_named_fn = node
        .parent()
        .and_then(|p| p.parent())
        .is_some_and(|gp| matches!(gp.kind(), "function" | "external_function"));
    if !belongs_to_named_fn {
        return;
    }
    let Some(name_node) = field_child(cursor, "name") else {
        return;
    };
    if name_node.kind() != "identifier" {
        return;
    }
    let name = node_text(name_node, source).to_owned();
    let line = line_of(name_node);
    let typeref = typeref_of(field_child(cursor, "type"), source);

    emit_tag(w, name, line, "z", |fields| {
        add_field(fields, "typeref", typeref);
    });
}

fn collect_pattern_bindings(cursor: &mut TreeCursor, source: &[u8], out: &mut Vec<(String, u32)>) {
    let node = cursor.node();
    match node.kind() {
        "identifier" => {
            out.push((node_text(node, source).to_owned(), line_of(node)));
        }
        "record_pattern_argument" => {
            let has_pattern = field_child(cursor, "pattern").is_some();
            if has_pattern {
                for_each_child!(cursor, {
                    if cursor.field_name() == Some("pattern") {
                        collect_pattern_bindings(cursor, source, out);
                    }
                });
            } else if let Some(label) = field_child(cursor, "label") {
                out.push((node_text(label, source).to_owned(), line_of(label)));
            }
        }
        "tuple_pattern"
        | "list_pattern"
        | "list_pattern_tail"
        | "record_pattern"
        | "record_pattern_arguments"
        | "bit_array_pattern"
        | "bit_array_segment"
        | "binary_expression" => {
            for_each_child!(cursor, {
                let child = cursor.node();
                if child.is_named()
                    && !matches!(
                        child.kind(),
                        "constructor_name"
                            | "remote_constructor_name"
                            | "bit_array_segment_options"
                            | "discard"
                            | "string"
                            | "integer"
                            | "float"
                            | "pattern_spread"
                    )
                {
                    collect_pattern_bindings(cursor, source, out);
                }
            });
        }
        _ => {}
    }
}

fn emit_local_binding(cursor: &mut TreeCursor, source: &[u8], w: &mut GleamWalker) {
    if w.scopes.last_key() != Some(ScopeKind::Function) || !w.base.tag_config.is_kind_enabled("l") {
        return;
    }
    let typeref = typeref_of(field_child(cursor, "type"), source);
    let mut bindings = Vec::new();
    let is_use_assignment = cursor.node().kind() == "use_assignment";
    for_each_child!(cursor, {
        let field = cursor.field_name();
        if is_use_assignment {
            if field != Some("type") && cursor.node().is_named() {
                collect_pattern_bindings(cursor, source, &mut bindings);
            }
        } else if matches!(field, Some("pattern" | "assign")) {
            collect_pattern_bindings(cursor, source, &mut bindings);
        }
    });
    let attach_typeref = bindings.len() == 1;
    for (name, line) in bindings {
        emit_tag(w, name, line, "l", |fields| {
            if attach_typeref {
                add_field(fields, "typeref", typeref.clone());
            }
        });
    }
}

fn process_node_inner(source: &[u8], cursor: &mut TreeCursor, w: &mut GleamWalker) -> bool {
    match cursor.node().kind() {
        "function" | "external_function" => emit_function(cursor, source, w),
        "constant" => {
            emit_constant(cursor, source, w);
            false
        }
        "type_definition" => emit_type_definition(cursor, source, w),
        "external_type" => {
            emit_external_type(cursor, source, w);
            false
        }
        "type_alias" => {
            emit_type_alias(cursor, source, w);
            false
        }
        "data_constructor" => emit_data_constructor(cursor, source, w),
        "data_constructor_argument" => {
            emit_data_constructor_field(cursor, source, w);
            false
        }
        "function_parameter" => {
            emit_parameter(cursor, source, w);
            false
        }
        "let" | "let_assert" | "use_assignment" => {
            emit_local_binding(cursor, source, w);
            false
        }
        _ => false,
    }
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
            let mut walker = GleamWalker {
                base: Context {
                    source_code,
                    lines,
                    file_name: path.into(),
                    tags,
                    tag_config: kinds,
                    user_config: config,
                },
                scopes: ScopeStack::new(),
            };
            walk_tree(cursor, &mut walker);
        },
    )
}
