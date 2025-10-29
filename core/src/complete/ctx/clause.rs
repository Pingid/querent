use crate::ast;
use crate::complete::ctx::NamePath;
use crate::span::Loc;

#[derive(Debug, Clone, PartialEq)]
pub enum Clause<'a> {
    FunctionParam { name: NamePath<'a>, arg: usize },
    Projection,
    From,
    Where,
    GroupBy,
    Unknown,
}

impl<'a> Clause<'a> {
    pub fn from_node(node: &ast::Node<'_>, text: &'a str, cursor: usize) -> Option<Clause<'a>> {
        node.find_map_rev(|node| match node {
            ast::Node::FunctionCallExpr(n) => {
                if !n.args.span.contains_inclusive(cursor) {
                    return None;
                }
                let arg = get_delimited_list_item_index(&n.args, cursor);
                Some(Some(Clause::FunctionParam {
                    name: NamePath::from_qualified_name(text, &n.name),
                    arg,
                }))
            }
            ast::Node::Projection(_) => {
                if !node.span().contains_inclusive(cursor) {
                    return None;
                }
                return Some(Some(Self::Projection));
            }
            _ => None,
        })?
    }
}

fn get_delimited_list_item_index<T>(list: &ast::DelimitedList<Loc<T>>, cursor: usize) -> usize {
    let mut index = 0;
    for (i, arg) in list.items.iter().enumerate() {
        let sep = list.seps.get(i).map(|s| s.span);
        if let Some(sep) = sep
            && cursor >= sep.end
        {
            index = i + 1;
        }
        if cursor < arg.span.start {
            return index;
        }
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex::lex;
    use crate::parse::parse_statement;

    macro_rules! assert_clause {
        ($text:expr => $pattern:pat $(if $guard:expr)? $(,)?) => {{
            let got = case($text);
            crate::assert_matches!($text, true, got, Some($pattern) $(if $guard)?)
        }};
        ($text:expr => ! $pattern:pat $(if $guard:expr)? $(,)?) => {{
            let got = case($text);
            crate::assert_matches!($text, false, got, Some($pattern) $(if $guard)?)
        }};
    }

    fn case(text: &str) -> Option<Clause<'static>> {
        let (text, cursor) = crate::test_util::get_leaky_static_caret_cursor(text);
        let spec = &crate::dialect::ansi::SPEC;
        let tokens = lex(spec, text);
        let stmt = parse_statement(&tokens)?;
        Clause::from_node(&ast::Node::Statement(&stmt), text, cursor)
    }

    #[test]
    fn test_select() {
        assert_clause!("SELECT ^" => Clause::Projection);
        assert_clause!("SELECT a^" => Clause::Projection);
        assert_clause!("SELECT a.b^" => Clause::Projection);
        assert_clause!("SELECT a, ^ FROM" => Clause::Projection);
        assert_clause!("SELECT (SELECT a^)" => Clause::Projection);
    }

    #[test]
    fn test_function_param() {
        assert_eq!(
            case("SELECT COUNT(^)^"),
            Some(Clause::FunctionParam {
                name: NamePath::from_slice(["COUNT"]),
                arg: 0,
            })
        );
        assert_clause!("SELECT COUNT^()" => ! Clause::FunctionParam { .. });
        assert_clause!("SELECT COUNT()^" => ! Clause::FunctionParam { .. });
        assert_clause!("SELECT COUNT(abc^)" => Clause::FunctionParam { arg: 0, .. });
        assert_clause!("SELECT COUNT(abc.^)" => Clause::FunctionParam { arg: 0, .. });
        assert_clause!("SELECT COUNT(abc,^)" => Clause::FunctionParam { arg: 1, .. });
        assert_clause!("SELECT COUNT(abc,^)" => Clause::FunctionParam { arg: 1, .. });
    }
}
