use crate::ast;
use crate::dialect::DialectSpec;
use crate::lex::lex;
use crate::parse::parse_statement_at_cursor;

mod clause;
mod cursor;
mod name_path;
mod scope;

pub use clause::*;
pub use cursor::*;
pub use name_path::*;
pub use scope::*;

#[derive(Debug)]
pub struct Ctx<'a> {
    /// The cursor information.
    pub cursor: Cursor<'a>,
    /// The target of the cursor.
    pub clause: Clause<'a>,
    /// The scope at the cursor position.
    pub scope: ScopeGraph<'a>,
}

impl<'a> Ctx<'a> {
    pub fn build(spec: &'a DialectSpec, text: &'a str, pos: usize) -> Option<Self> {
        let tokens = lex(spec, text);
        let Some(stmt) = parse_statement_at_cursor(&tokens, pos) else {
            return None;
        };
        let cursor = Cursor::new(&tokens, pos)?;
        let clause = Clause::from_node(&ast::Node::Statement(&stmt), text, pos)?;
        let scope = ScopeGraph::build(text, pos, ast::Node::Statement(&stmt));
        Some(Self {
            cursor,
            clause,
            scope,
        })
    }
}
