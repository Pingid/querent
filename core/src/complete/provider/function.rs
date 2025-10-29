use crate::complete::completion::Completion;
use crate::complete::completion::CompletionBuilder;
use crate::complete::completion::CompletionKind;
use crate::complete::completion::InsertTextFormat;
use crate::complete::context::AvailableFunction;
use crate::complete::context::ClauseKind;
use crate::complete::context::Context;
use crate::complete::context::Location;
use crate::lex::Keyword;
use crate::lex::TokenKind;

pub fn complete(ctx: &mut Context<'_>, builder: &mut CompletionBuilder) {
    if !should_complete(ctx) {
        return;
    }

    // Collect all available functions
    let available = ctx.scope.functions();

    for func in available {
        let mut completion = Completion::new(
            CompletionKind::Function,
            func.label(),
            ctx.cursor.replace,
            Some(vec![]),
            Some(func.detail()),
        );
        completion.insert_text_format = InsertTextFormat::Snippet;
        completion.insert_text = func.insert_text();
        builder.add(completion, 0);
    }
}

fn should_complete(ctx: &Context<'_>) -> bool {
    match ctx.clause {
        ClauseKind::Select => match &ctx.cursor.location {
            Location::Space(inner) => {
                matches!(
                    **inner,
                    Location::Comma | Location::Keyword(Keyword::Select)
                )
            }
            // Location::Dot => true,
            Location::Ident
                if ctx
                    .cursor
                    .preceding_matches([TokenKind::Comma, TokenKind::Identifier]) =>
            {
                true
            }
            _ => false,
        },
        _ => false,
    }
}

impl<'schema> AvailableFunction<'schema> {
    fn label(&self) -> String {
        format!(
            "{}({})",
            self.function_name(),
            self.parameter_types()
                .iter()
                .map(|ty| ty.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    }

    fn detail(&self) -> String {
        self.description().unwrap_or_else(|| self.function_name())
    }

    fn insert_text(&self) -> String {
        let postfix = match self.parameter_types().len() {
            0 => "".to_string(),
            n => ",".repeat(n - 1),
        };
        format!("{}($1{})", self.function_name(), postfix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema;
    use crate::test_util::CompletionTest;
    use crate::test_util::CompletionTestResult;
    use crate::test_util::SchemaCacheBuilder;

    #[test]
    fn completes_at_appropriate_locations() {
        case("SELECT a ^").assert_empty();
        case("SELECT a as^").assert_empty();
        case("SELECT a as b^").assert_empty();
        case("SELECT a as b ^").assert_empty();
    }

    #[test]
    fn completes_with_functions() {
        case("SELECT ^ ").assert_labels_contains(["COUNT(any)"]);
        case("SELECT a, ^ ").assert_labels_contains(["COUNT(any)"]);
    }

    fn case(input: &str) -> CompletionTestResult {
        CompletionTest::from_input(input)
            .with_schema(
                SchemaCacheBuilder::new()
                    .add_function(
                        "public",
                        "foo",
                        schema::FunctionType::Scalar,
                        &[schema::DataType::Text],
                        schema::DataType::Text,
                    )
                    .build(),
            )
            .run_with(complete)
    }
}
