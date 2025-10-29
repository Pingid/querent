use crate::complete::ctx::BindingKind;
use crate::complete::ctx::BoundColumn;
use crate::complete::ctx::Literal;
use crate::complete::ctx::NamePath;
use crate::complete::ctx::Origin;
use crate::complete::ctx::RelationBinding;
use crate::complete::ctx::ScopeGraph;
use crate::dialect::DialectSpec;
use crate::dialect::SpecFunction;
use crate::schema;

#[derive(Debug, Clone)]
pub struct ResolvedScope<'a> {
    spec: &'a DialectSpec,
    schema: &'a schema::Cache,
    graph: &'a ScopeGraph<'a>,
    projected: Option<Vec<ResolvedColumn<'a>>>,
    available: Option<Vec<ResolvedColumn<'a>>>,
    cte_names: Option<Vec<&'a str>>,
}

impl<'a> ResolvedScope<'a> {
    pub fn new(
        spec: &'a DialectSpec, schema: &'a schema::Cache, graph: &'a ScopeGraph<'a>,
    ) -> Self {
        Self {
            spec,
            graph,
            schema,
            projected: None,
            available: None,
            cte_names: None,
        }
    }
}

impl<'a> ResolvedScope<'a> {
    /// Returns an iterator over the bindings in the scope.
    pub fn bindings(&mut self) -> impl Iterator<Item = &RelationBinding<'a>> {
        self.graph.bindings.values()
    }

    /// Returns a vector of the names of the CTEs in the scope.
    pub fn ctes(&mut self) -> &Vec<&'a str> {
        self.cte_names
            .get_or_insert_with(|| get_cte_names(&self.graph))
    }

    /// Returns a vector column declared in the SELECT list.
    pub fn projected(&mut self) -> &Vec<ResolvedColumn<'a>> {
        self.projected
            .get_or_insert_with(|| resolve_projected_columns(&self.graph, self.schema).collect())
    }

    /// Returns all columns that can be referenced at the current cursor
    /// position.
    ///
    /// This includes columns from:
    /// - Base tables referenced in FROM/JOIN clauses
    /// - CTEs (Common Table Expressions) visible at this position
    /// - Subqueries with their projected columns
    pub fn available_columns(&mut self) -> &Vec<ResolvedColumn<'a>> {
        self.available
            .get_or_insert_with(|| resolve_available_columns(&self.graph, self.schema))
    }

    pub fn functions(&self) -> impl Iterator<Item = AvailableFunction<'a>> {
        get_available_functions(&self.spec, self.schema)
    }
}

#[derive(Debug, Clone, PartialEq, Hash, Eq)]
pub struct ResolvedColumn<'a> {
    pub name: String,
    pub source: ResolvedColumnSource<'a>,
    pub source_alias: Option<&'a str>,
    pub qualifier: NamePath<'a>,
}

impl<'a> ResolvedColumn<'a> {
    pub fn matches_source_name(&self, source_name: &String) -> bool {
        self.source_name().map_or(false, |x| x == source_name)
    }

    pub fn source_name(&self) -> Option<&str> {
        self.source_alias.or_else(|| match &self.source {
            ResolvedColumnSource::Schema(c) => c.table_name.as_ref().map(|s| s.as_str()),
            ResolvedColumnSource::Literal { .. } => None,
            ResolvedColumnSource::Unresolved(qualifier) => qualifier.second_last(),
            ResolvedColumnSource::Cte => None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Hash, Eq)]
pub enum ResolvedColumnSource<'a> {
    Cte,
    Schema(&'a schema::Column),
    Literal { ty: schema::DataType },
    Unresolved(NamePath<'a>),
}

impl<'a> ResolvedColumnSource<'a> {
    pub fn table_name(&self) -> Option<&str> {
        match self {
            ResolvedColumnSource::Schema(c) => c.table_name.as_ref().map(|s| s.as_str()),
            ResolvedColumnSource::Literal { .. } => None,
            ResolvedColumnSource::Unresolved(qualifier) => qualifier.second_last(),
            ResolvedColumnSource::Cte => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AvailableFunction<'schema> {
    Spec(&'static SpecFunction),
    Schema(&'schema schema::Function),
}

impl<'schema> AvailableFunction<'schema> {
    pub fn function_type(&self) -> schema::FunctionType {
        match self {
            AvailableFunction::Spec(func) => func.function_type,
            AvailableFunction::Schema(func) => func.function_type,
        }
    }
    pub fn function_name(&self) -> String {
        match self {
            AvailableFunction::Spec(func) => func.function_name.to_string(),
            AvailableFunction::Schema(func) => func.function_name.to_string(),
        }
    }
    pub fn parameter_types(&self) -> Vec<schema::DataType> {
        match self {
            AvailableFunction::Spec(func) => func.parameter_types.to_vec(),
            AvailableFunction::Schema(func) => func.parameter_types.to_vec(),
        }
    }

    pub fn description(&self) -> Option<String> {
        match self {
            AvailableFunction::Spec(func) => Some(func.description.to_string()),
            AvailableFunction::Schema(func) => func.description.clone(),
        }
    }
}

fn get_cte_names<'a>(graph: &ScopeGraph<'a>) -> Vec<&'a str> {
    graph
        .bindings
        .values()
        .filter_map(|r| match &r.kind {
            BindingKind::Cte(_) => r.alias,
            _ => None,
        })
        .collect::<Vec<_>>()
}

fn resolve_projected_columns<'a>(
    graph: &ScopeGraph<'a>, schema: &'a schema::Cache,
) -> impl Iterator<Item = ResolvedColumn<'a>> {
    graph
        .projected
        .iter()
        .flat_map(move |p| get_resolved_columns_for_bound_column(graph, schema, p))
}

fn resolve_available_columns<'a>(
    graph: &ScopeGraph<'a>, schema: &'a schema::Cache,
) -> Vec<ResolvedColumn<'a>> {
    let mut cols = Vec::new();
    for relation in graph.bindings.values() {
        match &relation.kind {
            BindingKind::Base(qualifier) => {
                cols.extend(find_columns_in_schema(schema, &qualifier, None).map(|x| {
                    ResolvedColumn {
                        name: x.column_name.clone(),
                        source: ResolvedColumnSource::Schema(x),
                        source_alias: relation.alias,
                        qualifier: qualifier.clone(),
                    }
                }))
            }
            BindingKind::Cte(scope) => {
                cols.extend(resolve_projected_columns(scope, schema).map(|mut x| {
                    x.source_alias = relation.alias;
                    x
                }))
            }
            BindingKind::Subquery(scope) => {
                let projected = resolve_projected_columns(scope, schema)
                    .into_iter()
                    .map(|mut x| {
                        x.source_alias = relation.alias;
                        x
                    })
                    .collect::<Vec<_>>();

                cols.extend(projected);
            }
        }
    }
    cols
}

fn get_resolved_columns_for_bound_column<'a>(
    graph: &ScopeGraph<'a>, schema: &'a schema::Cache, column: &BoundColumn<'a>,
) -> Vec<ResolvedColumn<'a>> {
    let mut cols = Vec::new();
    match &column.origin {
        Origin::BaseColumn { relation, name } => {
            if let Some(relation) = graph.bindings.get(relation) {
                match &relation.kind {
                    BindingKind::Base(qualifier) => {
                        // match find_column_in_schema(schema, &qualifier, Some(qualifier)) {
                        //     Some(c) => {
                        //         cols.push(ResolvedColumn {
                        //             name: column.name.to_string(),
                        //             source: ResolvedColumnSource::Schema(c),
                        //             source_alias: relation.alias,
                        //             qualifier: qualifier.clone(),
                        //         });
                        //     }
                        //     None => cols.push(ResolvedColumn {
                        //         name: column.name.to_string(),
                        //         source: ResolvedColumnSource::Unresolved(qualifier.clone()),
                        //         source_alias: relation.alias,
                        //         qualifier: qualifier.clone(),
                        //     }),
                        // }
                    }
                    BindingKind::Cte(scope) => {
                        // let matched =
                        //     resolve_projected_columns(scope, schema).find(|c| c.name == *name);
                        // if let Some(matched) = matched {
                        //     cols.push(ResolvedColumn {
                        //         name: matched.name.to_string(),
                        //         source: ResolvedColumnSource::Cte,
                        //         source_alias: relation.alias,
                        //         qualifier: column.name.clone(),
                        //     });
                        // }
                    }
                    BindingKind::Subquery(scope) => {
                        // let found: Vec<ResolvedColumn<'a>> =
                        //     resolve_projected_columns(scope, schema)
                        //         .filter(|c| c.name == *name)
                        //         .map(|mut x| {
                        //             x.source_alias = relation.alias;
                        //             x.qualifier = column.name.clone();
                        //             x
                        //         })
                        //         .collect::<Vec<_>>();

                        // cols.extend(found);
                    }
                }
            }
        }
        Origin::UnresolvedIdent(path) => {
            let column_name = path.0.last().copied();
            let found = find_columns_in_schema(schema, &path, column_name).collect::<Vec<_>>();

            if found.is_empty() {
                cols.push(ResolvedColumn {
                    name: column.name.to_string(),
                    source: ResolvedColumnSource::Unresolved(path.clone()),
                    source_alias: None,
                    qualifier: path.clone(),
                });
            } else {
                found.iter().for_each(|c| {
                    cols.push(ResolvedColumn {
                        name: c.column_name.clone(),
                        source: ResolvedColumnSource::Schema(c),
                        source_alias: None,
                        qualifier: path.clone(),
                    })
                });
            }
        }
        Origin::Star { relation } => {
            if let Some(relation) = relation.and_then(|r| graph.bindings.get(&r)) {
                match &relation.kind {
                    BindingKind::Base(qualifier) => {
                        cols.extend(find_columns_in_schema(schema, &qualifier, None).map(|c| {
                            ResolvedColumn {
                                name: c.column_name.clone(),
                                source: ResolvedColumnSource::Schema(c),
                                source_alias: None,
                                qualifier: qualifier.clone(),
                            }
                        }));
                    }
                    BindingKind::Cte(scope) => {
                        let projected = resolve_projected_columns(scope, schema);
                        cols.extend(projected.map(|mut x| {
                            x.source_alias = relation.alias;
                            x
                        }))
                    }
                    _ => {}
                };
            }
        }
        Origin::Constant(literal) => {
            let ty = match literal {
                Literal::Number => schema::DataType::Integer,
                Literal::Float => schema::DataType::Float,
                Literal::String => schema::DataType::Text,
                Literal::Boolean => schema::DataType::Boolean,
                Literal::Null => schema::DataType::Null,
            };
            cols.push(ResolvedColumn {
                name: column.name.to_string(),
                source: ResolvedColumnSource::Literal { ty },
                source_alias: None,
                qualifier: NamePath::default(),
            });
        }
    };
    cols
}

fn get_available_functions<'a>(
    spec: &DialectSpec, schema: &'a schema::Cache,
) -> impl Iterator<Item = AvailableFunction<'a>> {
    spec.functions
        .values()
        .map(|func| AvailableFunction::Spec(func))
        .chain(
            schema
                .get_functions()
                .iter()
                .map(|func| AvailableFunction::Schema(func)),
        )
}

fn find_columns_in_schema<'a>(
    schema: &'a schema::Cache, path: &NamePath<'a>, name: Option<&str>,
) -> impl Iterator<Item = &'a schema::Column> {
    schema
        .get_columns()
        .iter()
        .filter(move |c| matches_path(c, path, name))
}

fn find_column_in_schema<'a>(
    schema: &'a schema::Cache, path: &NamePath<'a>, name: Option<&str>,
) -> Option<&'a schema::Column> {
    schema
        .get_columns()
        .iter()
        .find(move |c| matches_path(c, path, name))
}

fn matches_path(c: &schema::Column, path: &NamePath<'_>, name: Option<&str>) -> bool {
    if let Some(t) = path.second_last()
        && c.table_name.as_ref().map_or(true, |c| c.as_str() != t)
    {
        return false;
    }
    if let Some(t) = path.third_last()
        && c.schema_name.as_ref().map_or(true, |c| c.as_str() != t)
    {
        return false;
    }
    if let Some(n) = name
        && c.column_name != n
    {
        return false;
    }
    true
}
