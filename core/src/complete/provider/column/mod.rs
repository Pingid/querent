use super::CompletionProviderParam;
// use crate::complete::completion::CompletionBuilder;
// use crate::complete::ctx::Ctx;
// use crate::complete::resolved::ResolvedScope;

mod helper;
mod select;
// mod where_;

pub fn complete(param: &mut CompletionProviderParam<'_>) {
    select::complete(param);
    // where_::complete(ctx, builder);
}
