use crate::complete::ctx::NamePath;
use crate::complete::provider::CompletionProviderParam;
use crate::complete::resolved::ResolvedColumn;
use crate::complete::resolved::ResolvedColumnSource;
use crate::schema;

#[derive(Debug, Clone, PartialEq)]
pub struct AvailableColumn<'a> {
    name: String,
    score: i8,
    source_alias: Option<&'a str>,
    qualifier: NamePath<'a>,
    source: AvailableColumnSource<'a>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AvailableColumnSource<'a> {
    Schema(&'a schema::Column),
    Unresolved { ty: Option<schema::DataType> },
}

impl<'a> From<ResolvedColumn<'a>> for AvailableColumn<'a> {
    fn from(col: ResolvedColumn<'a>) -> Self {
        match col.source {
            ResolvedColumnSource::Schema(c) => Self {
                name: col.name,
                score: 0,
                source_alias: col.source_alias,
                qualifier: col.qualifier,
                source: AvailableColumnSource::Schema(c),
            },
            ResolvedColumnSource::Literal { ty } => Self {
                name: col.name,
                score: 0,
                source_alias: col.source_alias,
                qualifier: col.qualifier,
                source: AvailableColumnSource::Unresolved {
                    ty: Some(ty.clone()),
                },
            },
            ResolvedColumnSource::Unresolved(qualifier) => Self {
                name: col.name,
                score: 0,
                source_alias: col.source_alias,
                qualifier,
                source: AvailableColumnSource::Unresolved { ty: None },
            },
            ResolvedColumnSource::Cte => Self {
                name: col.name,
                score: 0,
                source_alias: col.source_alias,
                qualifier: col.qualifier,
                source: AvailableColumnSource::Unresolved { ty: None },
            },
        }
    }
}

impl<'a> From<&'a schema::Column> for AvailableColumn<'a> {
    fn from(col: &'a schema::Column) -> Self {
        Self {
            score: 0,
            name: col.column_name.clone(),
            source_alias: None,
            qualifier: NamePath::default(),
            source: AvailableColumnSource::Schema(col),
        }
    }
}

impl<'a> AvailableColumn<'a> {
    pub fn name(&self) -> &String {
        &self.name
    }

    pub fn score(&self) -> i8 {
        self.score
    }

    pub fn update_score(&mut self, by: i8) {
        self.score += by;
    }

    pub fn schema_name(&self) -> Option<&'a str> {
        self.qualifier.third_last()
    }

    pub fn data_type(&self) -> Option<schema::DataType> {
        match &self.source {
            AvailableColumnSource::Schema(c) => Some(c.data_type.clone()),
            AvailableColumnSource::Unresolved { ty } => ty.clone(),
        }
    }

    /// Alias or else qualifier or else schema table name
    pub fn source_name(&self) -> Option<String> {
        self.source_alias
            .map(|x| x.to_string())
            .or_else(|| self.qualifier.second_last().map(|x| x.to_string()))
            .or_else(|| match &self.source {
                AvailableColumnSource::Schema(c) => c.table_name.clone(),
                AvailableColumnSource::Unresolved { .. } => None,
            })
    }

    /// Check if the column qualifier matches the other qualifier
    pub fn matches_qualifier(&self, qualifier: &NamePath<'a>) -> bool {
        true
        // let Some(qualifier) = qualifier else {
        //     return true;
        // };
        // match qualifier.len() {
        //     0 => true,
        //     1 => Some(qualifier[0].to_string()) == self.source_name(),
        //     _ => {
        //         Some(qualifier[0].to_string()) == self.source_name()
        //             && Some(qualifier[1]) == self.schema_name()
        //     }
        // }
    }

    /// Get the completion detail for the column
    pub fn detail(&self) -> String {
        match &self.source {
            AvailableColumnSource::Schema(c) => {
                detail(&NamePath::from(*c), &c.column_name, &Some(c.data_type))
            }
            AvailableColumnSource::Unresolved { ty } => detail(&self.qualifier, &self.name, &ty),
        }
    }
}

/// Get formatted detail for the column
fn detail<'a>(qualifier: &'a NamePath<'a>, name: &str, ty: &Option<schema::DataType>) -> String {
    let q = qualifier.to_string();
    let q = match q.is_empty() {
        false => format!("{}.{}", q, name),
        true => name.to_string(),
    };
    match ty {
        Some(ty) => format!("{} ({})", q, ty.to_string()),
        None => q,
    }
}

impl<'a> CompletionProviderParam<'a> {
    pub fn get_scope_available_columns(&mut self) -> Vec<AvailableColumn<'a>> {
        let mut cols = Vec::new();
        let available = self.resolved.available_columns().clone();

        // If no columns are available, add all columns from the schema.
        if available.is_empty() {
            for col in self.schema.get_columns().iter() {
                cols.push(AvailableColumn::from(col));
            }
        }

        // Add all available columns to the list.
        for col in available {
            cols.push(AvailableColumn::from(col));
        }

        // Filter out columns that don't match the qualifier.
        cols.retain(|col| col.matches_qualifier(&self.ctx.cursor.fragment));

        cols
    }
}

pub fn get_qualified_name(col: &AvailableColumn) -> Option<String> {
    let Some(table_name) = col.source_name() else {
        return None;
    };
    Some(format!("{}.{}", table_name, col.name()))
}

impl<'a> From<&'a schema::Column> for NamePath<'a> {
    fn from(col: &'a schema::Column) -> Self {
        match (&col.schema_name, &col.table_name) {
            (Some(schema_name), Some(table_name)) => {
                NamePath(vec![schema_name.as_str(), table_name.as_str()])
            }
            (Some(schema_name), None) => NamePath(vec![schema_name.as_str()]),
            (None, Some(table_name)) => NamePath(vec![table_name.as_str()]),
            (None, None) => NamePath(vec![]),
        }
    }
}
