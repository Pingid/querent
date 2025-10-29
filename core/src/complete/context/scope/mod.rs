//! Determines which tables and columns are visible and accessible for code
//! completion at a specific cursor position in a SQL query.
//!
//! The scope system analyzes the SQL AST to understand the query context and
//! provides completion candidates that are syntactically valid for that
//! position. For example, it knows which tables are in scope after a FROM
//! clause, which columns are accessible in a SELECT list based on joined
//! tables, and which aliases refer to which sources.
//!
//! ## Architecture
//!
//! Scope resolution happens in two phases:
//!
//! 1. **Relation Building** ([`builder::RelationsBuilder`]): Traverses the AST
//!    to extract all table references, joins, CTEs, and subqueries that are
//!    syntactically visible at the cursor position. This produces a
//!    [`Relations`] structure containing the raw relational context.
//!
//! 2. **Scope Resolution** ([`Scope`]): Takes the relations and
//!    [`schema::Cache`] to resolve qualified names, expand wildcards, and
//!    provide the final set of accessible tables and their columns for
//!    completion.

use crate::ast;
use crate::complete::context::StatementForCompletion;

mod builder;
mod relations;
mod scope;

pub use relations::*;
pub use scope::*;

impl<'a> From<&StatementForCompletion<'a>> for Scope<'a> {
    fn from(ctx: &StatementForCompletion<'a>) -> Self {
        Scope::new(
            ctx.spec,
            builder::RelationsBuilder::new(ctx.text, ctx.cursor, ast::Node::Statement(&ctx.stmt))
                .build(),
            ctx.schema,
        )
    }
}
