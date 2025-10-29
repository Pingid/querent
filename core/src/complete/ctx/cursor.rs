use crate::complete::ctx::name_path::NamePath;
use crate::lex::Token;
use crate::lex::TokenKind;
use crate::span::Span;

#[derive(Debug)]
pub struct Cursor<'a> {
    pub fragment: NamePath<'a>,
    pub after_space: bool,
    pub last_kind: CursorKind,
    pub replace: Span,
}

#[derive(Debug)]
pub enum CursorKind {
    Start,
    Comma,
    Dot,
}

impl<'a> Cursor<'a> {
    pub fn new(tokens: &[Token<'a>], cursor: usize) -> Option<Self> {
        let last_token_index = get_last_token_index(&tokens, cursor)?;
        let last_token = tokens.get(last_token_index)?;
        let fragment = NamePath::from_tokens(&tokens, last_token_index);
        let after_space = cursor > last_token.span.end;

        let last_kind = match last_token.kind {
            TokenKind::Comma => CursorKind::Comma,
            TokenKind::Dot => CursorKind::Dot,
            _ => CursorKind::Start,
        };

        let replace = match (after_space, last_token.kind) {
            (false, TokenKind::Identifier) => last_token.span,
            (false, TokenKind::IdentifierQuoted(q)) => {
                (last_token.span.start + 1..last_token.span.end - 1).into()
            }
            _ => Span::new(cursor, cursor),
        };

        Some(Self {
            fragment,
            after_space,
            last_kind,
            replace,
        })
    }
}

fn get_last_token_index(tokens: &[Token<'_>], cursor: usize) -> Option<usize> {
    let mut token_i = None;
    for (i, token) in tokens.iter().enumerate() {
        if token.span.start < cursor {
            token_i = Some(i);
        }
        if token.span.end >= cursor {
            return token_i;
        }
    }
    None
}
