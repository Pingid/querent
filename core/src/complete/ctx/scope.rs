use std::collections::HashMap;

use crate::ast;
use crate::complete::ctx::name_path::NamePath;
use crate::span::Loc;
use crate::span::Span;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScopeGraph<'a> {
    /// By alias or relation name -> RelationId (for quick lookup).
    pub by_name: HashMap<&'a str, BindingId>,
    /// All bound relations.
    pub bindings: HashMap<BindingId, RelationBinding<'a>>,
    /// Output columns of the innermost SELECT list (post-aliasing).
    pub projected: Vec<BoundColumn<'a>>,
    /// Columns referenced in the GROUP BY clause.
    pub grouped: Vec<BoundColumn<'a>>,
    /// Columns referenced in the ORDER BY clause.
    pub ordered: Vec<BoundColumn<'a>>,
}

/// Accessor methods for [`Relations`].
impl ScopeGraph<'_> {
    pub fn relation(&self, name: &str) -> Option<BindingId> {
        self.by_name.get(name).copied()
    }
}

/// Builder methods for [`Relations`].
impl<'a> ScopeGraph<'a> {
    pub fn build(text: &'a str, position: usize, ast: ast::Node<'_>) -> Self {
        ScopeBuilder::new(text, position, ast).build()
    }

    pub fn insert_relation(&mut self, kind: BindingKind<'a>, alias: Option<&'a str>) -> BindingId {
        let id = BindingId(self.bindings.len() as u32);

        self.bindings.insert(
            id,
            RelationBinding {
                id,
                kind,
                alias,
                columns: Vec::new(),
            },
        );

        if let Some(a) = alias {
            self.by_name.insert(a, id);
        }

        id
    }

    pub fn insert_column(
        &mut self, name: NamePath<'a>, origin: Origin<'a>, alias: Option<&'a str>,
    ) -> ColumnId {
        let id = ColumnId(self.projected.len() as u32);
        self.projected.push(BoundColumn {
            id,
            name,
            origin,
            alias,
        });
        id
    }
}

/// Unique handles so aliases & nested bindings are unambiguous.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct BindingId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColumnId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub struct RelationBinding<'a> {
    pub id: BindingId,
    pub kind: BindingKind<'a>,
    pub alias: Option<&'a str>,
    pub columns: Vec<BoundColumn<'a>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BindingKind<'a> {
    Base(NamePath<'a>),            // e.g. schema.table
    Cte(Box<ScopeGraph<'a>>),      // CTE with its relations
    Subquery(Box<ScopeGraph<'a>>), // keep for lazy expansion or rebuild
}

/// Column visible in a relation binding or projection output.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundColumn<'a> {
    pub id: ColumnId,
    pub name: NamePath<'a>, // visible name (incl. alias)
    pub origin: Origin<'a>, // lineage
    pub alias: Option<&'a str>,
}

/// Where a column ultimately comes from; enables lineage & re-type.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin<'a> {
    UnresolvedIdent(NamePath<'a>),
    Constant(Literal),
    /// Directly from a base table column.
    BaseColumn {
        relation: BindingId,
        name: NamePath<'a>, // base column name
    },
    /// From another bound column (used for SELECT passthrough, CTEs).
    // FromColumn(ColumnId),
    // /// Computed expression. Keep input lineage for “deep” tracking.
    // DerivedExpr {
    //     expr: Loc<ast::Expr>,
    //     inputs: Vec<Origin>,
    // },
    /// Wildcard expansion marker (resolved to concrete columns upstream).
    Star {
        relation: Option<BindingId>, // None => unqualified *
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Number,
    Float,
    String,
    Boolean,
    Null,
}

pub struct ScopeBuilder<'txt, 'ast> {
    pub text: &'txt str,
    pub position: usize,
    pub ast: ast::Node<'ast>,
}

impl<'txt, 'ast> ScopeBuilder<'txt, 'ast> {
    pub fn new(text: &'txt str, position: usize, ast: ast::Node<'ast>) -> Self {
        Self {
            text,
            position,
            ast,
        }
    }

    pub fn build(&self) -> ScopeGraph<'txt> {
        let query = self.ast.find_rev(
            |node| matches!(node, ast::Node::Query(q) if q.span.contains_inclusive(self.position) || (q.span.end <= self.position && self.text[q.span.end..self.position].chars().all(|c| c.is_whitespace()))),
        );

        let Some(query_node) = query else {
            return ScopeGraph::default();
        };
        self.gather_relations(query_node)
    }

    fn gather_relations(&self, query_node: impl Into<ast::Node<'ast>>) -> ScopeGraph<'txt> {
        let mut relations = ScopeGraph::default();
        let query_node = query_node.into();
        self.gather_ctes(&mut relations, query_node);
        self.gather_from(&mut relations, query_node);
        self.gather_projections(&mut relations, query_node);
        self.gather_group_by(&mut relations, query_node);
        self.gather_order_by(&mut relations, query_node);
        relations
    }

    fn gather_ctes(&self, scope: &mut ScopeGraph<'txt>, query_node: ast::Node<'ast>) {
        let ast::Node::Query(query) = query_node else {
            return;
        };

        let Some(with) = &query.item.with else {
            return;
        };

        // Process each CTE
        for cte in &with.item.ctes {
            let name = self.span_str(&cte.item.name);
            let cte_scope = self.gather_relations(&*cte.item.query);
            scope.insert_relation(BindingKind::<'txt>::Cte(Box::new(cte_scope)), Some(name));
        }
    }

    fn gather_from(&self, scope: &mut ScopeGraph<'txt>, query_node: ast::Node<'ast>) {
        let Some(select) = query_node.as_select() else {
            return;
        };

        let Some(from) = &select.from else {
            return;
        };

        // Collect all table factors from the FROM clause (including tables in JOINs)
        // Process each table reference (which may contain JOINs)
        for table_ref in &from.item.sources.items {
            self.gather_table_ref(scope, table_ref);
        }
    }

    fn gather_table_ref(&self, scope: &mut ScopeGraph<'txt>, table_ref: &Loc<ast::TableRef>) {
        match &table_ref.item {
            ast::TableRef::Factor(factor) => {
                self.gather_table_factor(scope, factor);
            }
            ast::TableRef::Join(join) => {
                // Process left side of join
                self.gather_table_ref(scope, &join.item.left);
                // Process right side of join
                self.gather_table_ref(scope, &join.item.right);
            }
        }
    }

    fn gather_table_factor(&self, scope: &mut ScopeGraph<'txt>, factor: &Loc<ast::TableFactor>) {
        match &factor.item {
            ast::TableFactor::Named(n) => {
                let path = NamePath::from_qualified_name(&self.text, &n.item.name);
                let alias = self.get_alias(&n.item.alias);

                // Check if this references a CTE
                if path.0.len() == 1 && scope.by_name.contains_key(&path.0[0]) {
                    // This is a reference to an existing CTE
                    if let Some(a) = alias
                        && let Some(&cte_id) = scope.by_name.get(&path.0[0])
                    {
                        scope.by_name.insert(a, cte_id);
                    }
                } else {
                    // Regular table
                    scope.insert_relation(BindingKind::Base(path), alias);
                }
            }
            ast::TableFactor::Subquery(n) => {
                let alias = n.item.alias.as_ref().map(|a| self.span_str(&a.span));
                let inner_scope: ScopeGraph<'txt> =
                    self.gather_relations(ast::Node::Query(&n.item.query));
                let kind = BindingKind::<'txt>::Subquery(Box::new(inner_scope));
                scope.insert_relation(kind, alias);
            }
            ast::TableFactor::Parenthesized(table_ref) => {
                self.gather_table_ref(scope, table_ref);
            }
            ast::TableFactor::Function(_) => {
                // TODO: Handle table functions
            }
        }
    }

    fn gather_projections(&self, scope: &mut ScopeGraph<'txt>, query_node: ast::Node<'ast>) {
        let Some(select) = query_node.as_select() else {
            return;
        };

        for item in &select.projection.list.items {
            let alias = item.alias.map(|x| self.span_str(&x.span));
            let name = self.projection_name(&item.expr);
            scope.insert_column(name, self.column_origin(scope, &item.expr), alias);
        }
    }

    fn gather_group_by(&self, scope: &mut ScopeGraph<'txt>, query_node: ast::Node<'ast>) {
        let Some(select) = query_node.as_select() else {
            return;
        };

        let Some(group_by) = &select.group_by else {
            return;
        };

        // Extract column references from GROUP BY items
        for item in &group_by.item.items.items {
            if let ast::GroupByItem::Expr(expr) = &item.item {
                // Only extract simple column references
                if let ast::Expr::Name(_name) = &expr.item {
                    // Get the column name and qualifier
                    let name = self.projection_name(expr);
                    let origin = self.column_origin(scope, expr);
                    let id = ColumnId(scope.grouped.len() as u32);
                    scope.grouped.push(BoundColumn {
                        id,
                        name,
                        origin,
                        alias: None,
                    });
                }
            }
        }
    }

    fn gather_order_by(&self, scope: &mut ScopeGraph<'txt>, query_node: ast::Node<'ast>) {
        let ast::Node::Query(query) = query_node else {
            return;
        };

        let Some(tail) = &query.item.tail else {
            return;
        };

        let Some(order_by) = &tail.item.order_by else {
            return;
        };

        // Extract column references from ORDER BY items
        for item in &order_by.item.items.items {
            let expr = &item.item.expr;
            // Only extract simple column references
            if let ast::Expr::Name(_name) = &expr.item {
                // Get the column name and qualifier
                let name = self.projection_name(expr);
                let origin = self.column_origin(scope, expr);
                let id = ColumnId(scope.ordered.len() as u32);
                scope.ordered.push(BoundColumn {
                    id,
                    name,
                    origin,
                    alias: None,
                });
            }
        }
    }

    fn column_origin(&self, scope: &ScopeGraph<'txt>, expr: &Loc<ast::Expr>) -> Origin<'txt> {
        if let ast::Expr::Literal(literal) = &expr.item {
            match &literal.item {
                ast::Literal::Number(_) => return Origin::Constant(Literal::Number),
                &ast::Literal::Boolean(_) => return Origin::Constant(Literal::Boolean),
                &ast::Literal::String(_) => return Origin::Constant(Literal::String),
                &ast::Literal::Null => return Origin::Constant(Literal::Null),
                _ => return Origin::UnresolvedIdent(NamePath(vec![])),
            };
        };

        let ast::Expr::Name(name) = &expr.item else {
            return Origin::UnresolvedIdent(NamePath(vec![]));
        };

        let name_path = NamePath::from_qualified_name(self.text, name);

        // let qualifier = self.get_qualifier(name);
        let relation = name_path
            .second_last()
            .and_then(|x| scope.by_name.get(x))
            .or_else(|| name_path.last().and_then(|x| scope.by_name.get(x)))
            .copied();

        // Check for star expression
        if let Some(last) = name.parts.items.last()
            && matches!(last.item, ast::NamePart::Star)
        {
            return Origin::Star { relation };
        }

        if let Some(relation) = relation {
            return Origin::BaseColumn {
                relation,
                name: name_path,
            };
        }

        Origin::UnresolvedIdent(name_path)
    }

    fn projection_name(&self, expr: &Loc<ast::Expr>) -> NamePath<'txt> {
        match &expr.item {
            ast::Expr::Name(name) => NamePath::from_qualified_name(self.text, name),
            _ => NamePath::default(),
        }
    }

    fn get_alias(&self, alias: &Option<Loc<Span>>) -> Option<&'txt str> {
        match alias {
            Some(a) => Some(self.span_str(&a.span)),
            None => None,
        }
    }

    fn span_str(&self, span: &ast::SpannedStr) -> &'txt str {
        span.as_str(self.text)
    }
}
