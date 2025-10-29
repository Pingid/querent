use crate::ast;
use crate::lex::Token;
use crate::lex::TokenKind;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct NamePath<'a>(pub Vec<&'a str>);

impl<'a> NamePath<'a> {
    pub fn nth_from_end(&self, n: usize) -> Option<&'a str> {
        match self.0.len() > n {
            true => self.0.get(self.0.len().saturating_sub(n + 1)).map(|x| *x),
            false => None,
        }
    }
    pub fn last(&self) -> Option<&'a str> {
        self.nth_from_end(0)
    }
    pub fn second_last(&self) -> Option<&'a str> {
        self.nth_from_end(1)
    }
    pub fn third_last(&self) -> Option<&'a str> {
        self.nth_from_end(2)
    }

    pub fn to_string(&self) -> String {
        self.0.join(".")
    }

    pub fn matches_string(&self, string: &str) -> bool {
        self.to_string() == string
    }

    pub fn from_qualified_name(text: &'a str, name: &ast::QualifiedName) -> NamePath<'a> {
        Self(
            name.parts
                .items
                .iter()
                .map(|part| part.span.as_str(text))
                .collect::<Vec<_>>(),
        )
    }

    pub fn from_tokens(tokens: &[Token<'a>], offset: usize) -> Self {
        let mut i = offset;
        let mut parts = Vec::new();
        loop {
            let token = tokens[offset];
            match token.kind {
                TokenKind::Identifier => parts.push(token.text),
                TokenKind::IdentifierQuoted(q) => parts.push(q.strip_quotes(token.text)),
                _ => break,
            }
            if matches!(tokens[i.saturating_sub(1)].kind, TokenKind::Dot) && i > 1 {
                i = i.saturating_sub(2);
            } else {
                break;
            }
        }
        parts.reverse();
        Self(parts)
    }

    pub fn from_slice<const N: usize>(slice: [&'a str; N]) -> Self {
        Self(slice.to_vec())
    }
}
