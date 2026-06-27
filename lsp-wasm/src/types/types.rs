pub use querent_core::dialect::DialectKind;
pub use querent_core::schema::Cache;
pub use querent_core::schema::Column;
pub use querent_core::schema::DataType;
pub use querent_core::schema::FuncReturnType;
pub use querent_core::schema::Function;
pub use querent_core::schema::Table;
pub use querent_lsp::LspServerConfig;

// Define Queries here so we can use TS::decl() on it
#[derive(ts_rs::TS)]
#[ts(optional_fields)]
#[allow(dead_code)]
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct IntrospectionQueries {
    pub functions: Option<String>,
    pub tables: Option<String>,
    pub columns: Option<String>,
}

impl From<DialectKind> for IntrospectionQueries {
    fn from(kind: DialectKind) -> Self {
        Self {
            functions: kind.introspect_functions().map(|s| s.to_string()),
            tables: kind.introspect_tables().map(|s| s.to_string()),
            columns: kind.introspect_columns().map(|s| s.to_string()),
        }
    }
}
