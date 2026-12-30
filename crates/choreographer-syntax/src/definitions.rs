//! Finds the functions, methods and types of a file.
//!
//! The grammars bring queries for this (`tags.scm`), but these lack what makes a name useful, such
//! as the type of an `impl`, and match comments in a way that is slow in long files. So this walks
//! once through the tree and knows the few kinds of nodes that matter.

use crate::Language;
use crate::parse::{Limit, parse};
use tree_sitter::Node;

/// Names are cut there, and what is even deeper keeps the surroundings that are known by then.
/// Nested code could otherwise need very much memory.
const MAX_NAME: usize = 200;
/// A comment further right in its line has something before it.
const MAX_INDENT: usize = 400;
/// After so many nodes, it looks at the time.
const NODES: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefinitionKind {
    /// Also a method or a macro.
    Function,
    /// A type, or a block that implements one.
    Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub kind: DefinitionKind,
    /// With its surroundings, as usual in the language, such as `App::new` or `Graph#add`.
    pub name: String,
    /// What tells apart several with this name: the trait that a method belongs to, or `get`.
    pub detail: Option<String>,
    /// The lines of the text, from 1, with the comments and attributes directly above it.
    pub first: usize,
    pub last: usize,
    /// The line where the definition itself starts, without what is above it.
    pub line: usize,
}

/// Lines directly above something, which belong to it.
struct Above {
    first: usize,
    last: usize,
}

/// What surrounds the nodes at a greater depth.
#[derive(Default)]
struct Scope {
    depth: usize,
    name: String,
    /// The trait of an `impl`.
    detail: Option<String>,
    /// Inside `class << self` of Ruby.
    is_singleton: bool,
}

/// What a node means.
enum Meaning {
    Nothing,
    /// A definition inside starts here, such as after `export`.
    Wrapper,
    /// It gives names their surroundings.
    Scope(Scope),
    Definition {
        kind: DefinitionKind,
        name: String,
        detail: Option<String>,
        /// What is inside gets this in front of its name.
        inside: Option<Scope>,
    },
}

/// In the order in which they start. Returns nothing if it takes too long.
pub fn definitions(language: Language, text: &str, limit: &Limit) -> Option<Vec<Definition>> {
    let tree = parse(language.load(), text, &[], limit)?;
    let mut cursor = tree.walk();
    let mut definitions = Vec::new();
    let mut scopes = vec![Scope::default()];
    let mut above: Option<Above> = None;
    // The root has 1, so that the outermost scope never ends.
    let mut depth = 1;
    let mut count = 0_usize;
    loop {
        count += 1;
        if count.is_multiple_of(NODES) && limit.check().is_break() {
            return None;
        }
        let node = cursor.node();
        let (line, last) = lines(node);
        let mut enters = node.is_named();
        if enters && is_above(node.kind()) {
            enters = false;
            above = is_alone(node, text).then(|| match above.take() {
                Some(before) if line <= before.last.saturating_add(1) => Above {
                    first: before.first,
                    last: last.max(before.last),
                },
                _ => Above { first: line, last },
            });
        } else if enters && !matches!(node.kind(), "body_statement" | "block") {
            // Before the first definition of such a body, a comment can be outside of it.
            let before = above.take();
            let before = before.filter(|above| line <= above.last.saturating_add(1));
            let first = before.map_or(line, |above| above.first.min(line));
            let scope = scopes.last()?;
            match meaning(language, node, text, scope) {
                Meaning::Nothing => {}
                Meaning::Wrapper => {
                    above = Some(Above {
                        first,
                        last: usize::MAX,
                    });
                }
                Meaning::Scope(scope) => scopes.push(Scope { depth, ..scope }),
                Meaning::Definition {
                    kind,
                    name,
                    detail,
                    inside,
                } => {
                    definitions.push(Definition {
                        kind,
                        name,
                        detail,
                        first,
                        last,
                        line,
                    });
                    scopes.extend(inside.map(|scope| Scope { depth, ..scope }));
                }
            }
        }
        if enters && cursor.goto_first_child() {
            depth += 1;
            continue;
        }
        loop {
            while scopes.last().is_some_and(|scope| scope.depth >= depth) {
                scopes.pop();
            }
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return Some(definitions);
            }
            above = None;
            depth -= 1;
        }
    }
}

/// The first and last line. Some nodes end with a line break.
fn lines(node: Node<'_>) -> (usize, usize) {
    let (start, end) = (node.start_position(), node.end_position());
    let has_more = end.column > 0 || end.row == start.row;
    (start.row + 1, end.row + usize::from(has_more))
}

fn is_above(kind: &str) -> bool {
    matches!(
        kind,
        "comment" | "line_comment" | "block_comment" | "attribute_item" | "decorator"
    )
}

/// Whether nothing is before it in its line, and it is not about what is around it.
fn is_alone(node: Node<'_>, text: &str) -> bool {
    let (start, column) = (node.start_byte(), node.start_position().column);
    let before = text.get(start.saturating_sub(column)..start);
    let content = text.get(node.byte_range()).unwrap_or_default();
    column <= MAX_INDENT
        && before.is_some_and(|before| before.trim().is_empty())
        && !["//!", "/*!"].iter().any(|sign| content.starts_with(sign))
}

/// The text of a node in one line.
fn text_of(node: Node<'_>, text: &str) -> String {
    let text = text.get(node.byte_range()).unwrap_or_default();
    let text: String = text.chars().take(MAX_NAME).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Scope {
    fn join(&self, separator: &str, name: &str) -> String {
        match self.name.is_empty() {
            true => name.to_owned(),
            false => format!("{}{separator}{name}", self.name),
        }
    }

    /// The scope inside something with this complete name.
    fn inside(&self, name: &str) -> Self {
        let name = match name.len() > MAX_NAME {
            true => &self.name,
            false => name,
        };
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }
}

fn meaning(language: Language, node: Node<'_>, text: &str, scope: &Scope) -> Meaning {
    let field = |name| node.child_by_field_name(name);
    let name = field("name").map(|name| text_of(name, text));
    match language {
        Language::Rust => rust(node, text, scope, name),
        Language::Ruby => ruby(node, text, scope, name),
        Language::Python => match (node.kind(), name) {
            ("decorated_definition", _) => Meaning::Wrapper,
            ("class_definition", Some(name)) => define(scope, DefinitionKind::Type, ".", &name),
            ("function_definition", Some(name)) => {
                define(scope, DefinitionKind::Function, ".", &name)
            }
            _ => Meaning::Nothing,
        },
        Language::JavaScript | Language::TypeScript | Language::Tsx => {
            javascript(node, text, scope, name)
        }
        _ => Meaning::Nothing,
    }
}

fn define(scope: &Scope, kind: DefinitionKind, separator: &str, name: &str) -> Meaning {
    let name = scope.join(separator, name);
    Meaning::Definition {
        kind,
        detail: scope.detail.clone(),
        inside: Some(scope.inside(&name)),
        name,
    }
}

fn rust(node: Node<'_>, text: &str, scope: &Scope, name: Option<String>) -> Meaning {
    let kind = match node.kind() {
        "function_item" | "function_signature_item" => DefinitionKind::Function,
        "macro_definition" => {
            let name = name.map(|name| format!("{name}!"));
            return name.map_or(Meaning::Nothing, |name| {
                define(scope, DefinitionKind::Function, "::", &name)
            });
        }
        "struct_item" | "enum_item" | "union_item" | "trait_item" | "type_item" => {
            DefinitionKind::Type
        }
        "mod_item" => {
            let name = scope.join("::", &name.unwrap_or_default());
            return Meaning::Scope(scope.inside(&name));
        }
        "impl_item" => {
            let Some(of) = node.child_by_field_name("type") else {
                return Meaning::Nothing;
            };
            // `Order<T>` is just `Order` in the names of its methods.
            let is_generic = of.kind() == "generic_type";
            let short = is_generic.then(|| of.child_by_field_name("type")).flatten();
            let short = scope.join("::", &text_of(short.unwrap_or(of), text));
            let implemented = node.child_by_field_name("trait");
            let implemented = implemented.map(|one| text_of(one, text));
            let full = scope.join("::", &text_of(of, text));
            return Meaning::Definition {
                kind: DefinitionKind::Type,
                name: match &implemented {
                    Some(one) => format!("impl {one} for {full}"),
                    None => format!("impl {full}"),
                },
                detail: None,
                inside: Some(Scope {
                    detail: implemented,
                    ..scope.inside(&short)
                }),
            };
        }
        _ => return Meaning::Nothing,
    };
    name.map_or(Meaning::Nothing, |name| define(scope, kind, "::", &name))
}

fn ruby(node: Node<'_>, text: &str, scope: &Scope, name: Option<String>) -> Meaning {
    let method = |name| Meaning::Definition {
        kind: DefinitionKind::Function,
        name,
        detail: None,
        // A method inside another one belongs to the class, too.
        inside: None,
    };
    match (node.kind(), name) {
        ("class" | "module", Some(name)) => define(scope, DefinitionKind::Type, "::", &name),
        ("singleton_class", _) => Meaning::Scope(Scope {
            is_singleton: true,
            ..scope.inside(&scope.name)
        }),
        ("method", Some(name)) => {
            let separator = if scope.is_singleton { "." } else { "#" };
            method(scope.join(separator, &name))
        }
        ("singleton_method", Some(name)) => {
            let object = node.child_by_field_name("object");
            let object = object.map(|object| text_of(object, text));
            method(match object.filter(|object| object != "self") {
                Some(object) => format!("{object}.{name}"),
                None => scope.join(".", &name),
            })
        }
        _ => Meaning::Nothing,
    }
}

fn javascript(node: Node<'_>, text: &str, scope: &Scope, name: Option<String>) -> Meaning {
    let field = |name| node.child_by_field_name(name);
    let kind = match node.kind() {
        "export_statement"
        | "ambient_declaration"
        | "lexical_declaration"
        | "variable_declaration"
        | "expression_statement" => return Meaning::Wrapper,
        "class"
        | "class_declaration"
        | "abstract_class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "type_alias_declaration" => DefinitionKind::Type,
        "internal_module" | "module" => {
            let name = scope.join(".", &name.unwrap_or_default());
            return Meaning::Scope(scope.inside(&name));
        }
        "function_declaration"
        | "generator_function_declaration"
        | "function_signature"
        | "method_definition"
        | "method_signature"
        | "abstract_method_signature" => {
            let mut children = node.walk();
            let mut children = node.children(&mut children);
            let access = children.find(|child| matches!(child.kind(), "get" | "set"));
            let Some(name) = name else {
                return Meaning::Nothing;
            };
            let mut found = define(scope, DefinitionKind::Function, ".", &name);
            if let Meaning::Definition { detail, .. } = &mut found {
                *detail = access.map(|access| access.kind().to_owned());
            }
            return found;
        }
        // Names that are given to a function, a class or an object.
        "variable_declarator"
        | "field_definition"
        | "public_field_definition"
        | "pair"
        | "assignment_expression" => {
            let named = field("name")
                .or_else(|| field("property"))
                .or_else(|| field("key"))
                .or_else(|| field("left"));
            let value = field("value").or_else(|| field("right"));
            let Some((named, value)) = named.zip(value) else {
                return Meaning::Nothing;
            };
            let name = text_of(named, text);
            return match value.kind() {
                "arrow_function" | "function_expression" | "generator_function" => {
                    define(scope, DefinitionKind::Function, ".", &name)
                }
                "class" if value.child_by_field_name("name").is_none() => {
                    define(scope, DefinitionKind::Type, ".", &name)
                }
                "object" => Meaning::Scope(scope.inside(&scope.join(".", &name))),
                _ => Meaning::Nothing,
            };
        }
        _ => return Meaning::Nothing,
    };
    name.map_or(Meaning::Nothing, |name| define(scope, kind, ".", &name))
}
