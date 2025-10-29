use crate::complete::ctx::Ctx;
use crate::complete::provider::CompletionProviderParam;
use crate::complete::resolved::ResolvedScope;
use crate::dialect::DialectSpec;
use crate::doc::Content;
use crate::schema;

pub mod completion;
pub mod context;
pub mod ctx;
pub mod provider;
pub mod resolved;

pub struct Engine {
    pub spec: &'static DialectSpec,
    pub schema: schema::Cache,
}

impl Engine {
    pub fn new(spec: &'static DialectSpec, schema: schema::Cache) -> Self {
        Self { spec, schema }
    }

    pub fn complete(&self, doc: &Content) -> completion::Completions {
        complete(&self.spec, &self.schema, doc)
    }
}

pub fn complete(
    spec: &DialectSpec, schema: &schema::Cache, doc: &Content,
) -> completion::Completions {
    let text = doc.to_string();
    let cursor = doc.cursor().min(text.len());
    let mut builder = completion::CompletionBuilder::new();
    // let Some(mut ctx) = context::Context::build(spec, schema, &text, cursor) else {
    //     return builder.empty();
    // };
    let Some(ctx) = Ctx::build(spec, &text, cursor) else {
        return builder.empty();
    };
    provider::complete(&mut CompletionProviderParam {
        ctx: &ctx,
        schema,
        resolved: &mut ResolvedScope::new(spec, schema, &ctx.scope),
        builder: &mut builder,
    });
    builder.build(ctx.cursor.fragment.last(), ctx.cursor.replace)
}
