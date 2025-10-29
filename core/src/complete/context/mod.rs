//! Context analysis for SQL code completion.
//!
//! This module provides the [`Context`] structure, which aggregates all the
//! information needed to generate accurate completion suggestions at a specific
//! cursor position in a SQL query.
//!
//! ## Overview
//!
//! The completion context combines multiple analysis layers:
//!
//! - **Lexical context** ([`Cursor`]): Information about the token at the
//!   cursor position, including its location, preceding tokens, and whether
//!   it's at the start/end of an identifier
//!
//! - **Syntactic context** ([`ClauseKind`]): Which SQL clause the cursor is
//!   located in (SELECT, FROM, WHERE, JOIN, etc.)
//!
//! - **Semantic context** ([`Scope`]): Which tables and columns are visible and
//!   accessible at the cursor position based on the query structure

use crate::ast;
use crate::dialect::DialectSpec;
use crate::lex::Token;
use crate::lex::lex;
use crate::parse::parse_statement_at_cursor;
use crate::schema;
use crate::span::Loc;

mod clause;
mod cursor;
mod scope;

pub use clause::*;
pub use cursor::*;
pub use scope::*;

#[derive(Debug)]
pub struct Context<'a> {
    pub text: &'a str,
    pub tokens: Vec<Token<'a>>,
    pub schema: &'a schema::Cache,
    pub spec: &'a DialectSpec,
    pub cursor: Cursor<'a>,
    pub scope: Scope<'a>,
    pub clause: ClauseKind,
    // pub kind: CursorScope<'a>,
}

impl<'a> Context<'a> {
    pub fn build(
        spec: &'a DialectSpec, schema: &'a schema::Cache, text: &'a str, cursor: usize,
    ) -> Option<Self> {
        let Some(stmt) = StatementForCompletion::from_parsed(spec, schema, text, cursor) else {
            return None;
        };
        let cursor = Cursor::from(&stmt);
        let scope = Scope::from(&stmt);
        let clause = ClauseKind::from(&stmt);
        // let kind = CursorScope::build(&stmt)?;
        Some(Self {
            text,
            tokens: stmt.tokens,
            schema,
            spec,
            cursor,
            scope,
            clause,
            // kind,
        })
    }
}

pub struct StatementForCompletion<'a> {
    pub stmt: Loc<ast::Statement>,
    pub spec: &'a DialectSpec,
    pub schema: &'a schema::Cache,
    pub tokens: Vec<Token<'a>>,
    pub text: &'a str,
    pub cursor: usize,
}

impl<'a> StatementForCompletion<'a> {
    pub fn from_parsed(
        spec: &'a DialectSpec, schema: &'a schema::Cache, text: &'a str, cursor: usize,
    ) -> Option<Self> {
        let tokens = lex(spec, text);
        let Some(stmt) = parse_statement_at_cursor(&tokens, cursor) else {
            return None;
        };
        Some(Self {
            spec,
            schema,
            tokens,
            stmt,
            text,
            cursor,
        })
    }
}

#[cfg(test)]
impl StatementForCompletion<'static> {
    pub fn ansi(text: &str) -> Self {
        let schema = Box::leak(Box::new(crate::schema::Cache::default()));
        Self::ansi_with_schema(text, &*schema)
    }

    pub fn ansi_with_schema(text: &str, schema: &'static schema::Cache) -> Self {
        let (text, cursor) = crate::test_util::get_leaky_static_caret_cursor(text);
        let spec = &crate::dialect::ansi::SPEC;
        StatementForCompletion::from_parsed(spec, schema, &text, cursor).unwrap()
    }
}
