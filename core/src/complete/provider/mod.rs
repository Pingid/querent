use super::completion::CompletionBuilder;
use super::context::Context;
use crate::complete::ctx::Ctx;
use crate::complete::resolved::ResolvedScope;
use crate::dialect::DialectSpec;
use crate::schema;

mod column;
// mod function;
// mod keyword;
// mod operator;
// mod table;

pub fn complete(param: &mut CompletionProviderParam<'_>) {
    column::complete(param);
    //     keyword::complete(ctx, builder);
    //     table::complete(ctx, builder);
    //     operator::complete(ctx, builder);
    //     function::complete(ctx, builder);
}

#[derive(Debug)]
pub struct CompletionProviderParam<'a> {
    pub ctx: &'a Ctx<'a>,
    pub schema: &'a schema::Cache,
    pub resolved: &'a mut ResolvedScope<'a>,
    pub builder: &'a mut CompletionBuilder,
}

#[cfg(test)]
use crate::test_util::CompletionTest;
#[cfg(test)]
use crate::test_util::CompletionTestResult;

#[cfg(test)]
impl CompletionTest {
    pub fn run_provider(
        self, complete: impl Fn(&mut CompletionProviderParam<'_>),
    ) -> CompletionTestResult {
        use crate::dialect::ansi;
        use crate::test_util::get_caret_cursor;

        let (input, cursor) = get_caret_cursor(&self.input);
        let spec = self.spec.as_ref().unwrap_or(&ansi::SPEC);
        let mut ctx = Ctx::build(spec, &input, cursor).unwrap();
        let mut builder = CompletionBuilder::new();

        complete(&mut CompletionProviderParam {
            ctx: &ctx,
            schema: &self.schema,
            resolved: &mut ResolvedScope::new(spec, &self.schema, &ctx.scope),
            builder: &mut builder,
        });

        CompletionTestResult {
            query: input.to_string(),
            completions: builder.build(ctx.cursor.fragment.last(), ctx.cursor.replace),
        }
    }
}
