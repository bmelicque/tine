mod diagnostics;
mod expressions;
mod graph;
mod items;
mod patterns;
mod statements;
mod types;

#[cfg(test)]
mod test_utils;
mod tokens;
mod utils;

pub use graph::{parse_project, Loader, ProjectParser};
use std::{iter::Peekable, ops::Range};
use tine_ast as ast;
use tine_common::{
    diagnostics::{Diagnostic, DiagnosticLevel},
    locations::{Location, Span},
};

use crate::{
    diagnostics::{ParserError, SyntaxError},
    graph::ModuleId,
    tokens::Token,
};
use logos::{Logos, SpannedIter};

#[derive(Debug, Default, Clone, Copy)]
pub struct ExpressionCtx {
    no_braces: bool,
}
impl ExpressionCtx {
    pub fn braces(&self) -> bool {
        !self.no_braces
    }

    pub fn with_braces() -> Self {
        Self { no_braces: false }
    }

    pub fn without_braces() -> Self {
        Self { no_braces: true }
    }
}

pub struct Parser<'src> {
    module: ModuleId,
    src: &'src str,
    diagnostics: Vec<(ParserError, Location)>,
    tokens: Peekable<SpannedIter<'src, Token>>,
    /// `true` if the current context is a binding which could produce mutable
    /// values.
    in_mutable_binding: bool,
}

pub struct ParseResult {
    pub node: ast::Program,
    pub diagnostics: Vec<Diagnostic>,
}

impl<'src> Parser<'src> {
    pub fn new(module: ModuleId, src: &'src str) -> Self {
        let tokens = Token::lexer(src).spanned().peekable();
        Parser {
            module,
            src,
            tokens,
            diagnostics: Vec::new(),
            in_mutable_binding: false,
        }
    }

    pub fn parse(mut self) -> ParseResult {
        let span = Span::new(0, self.src.len() as u32);
        let loc = Location::new(self.module, span);
        let mut items = Vec::new();
        while let Some(_) = self.tokens.peek() {
            match self.parse_item() {
                Some(item) => items.push(item),
                None => {}
            }

            match self.tokens.peek() {
                Some((Ok(Token::LineComment(_)), _)) => {
                    let comment: ast::Statement = self.parse_comment().into();
                    items.push(comment.into());
                }
                Some((Ok(Token::Newline), _)) => {
                    self.tokens.next();
                }
                Some(_) => {
                    self.recover_at(&[Token::Newline]);
                }
                None => {}
            }
        }

        ParseResult {
            node: ast::Program { loc, items },
            diagnostics: self
                .diagnostics
                .drain(..)
                .map(|(error, loc)| Diagnostic {
                    level: DiagnosticLevel::Error,
                    loc,
                    message: error.message(),
                })
                .collect(),
        }
    }

    pub fn localize(&self, range: Range<usize>) -> Location {
        Location::new(self.module, Span::new(range.start as u32, range.end as u32))
    }

    fn next_range(&mut self) -> Range<usize> {
        match self.tokens.peek() {
            Some((_, range)) => range.clone(),
            None => {
                let start = self.src.len();
                start..start
            }
        }
    }
    fn next_loc(&mut self) -> Location {
        let range = self.next_range();
        self.localize(range)
    }

    fn eat(&mut self, tokens: &[Token]) -> Range<usize> {
        match self.tokens.next() {
            Some((Ok(tok), range)) if tokens.contains(&tok) => range,
            _ => panic!("expected one of {:?}", tokens),
        }
    }

    fn maybe_eat<F, R>(&mut self, test: F) -> Option<(R, Location)>
    where
        F: Fn(&Token) -> Option<R>,
    {
        let (Ok(token), range) = self.tokens.peek()? else {
            return None;
        };
        match test(token) {
            Some(data) => {
                let range = range.clone();
                let loc = self.localize(range);
                self.tokens.next();
                Some((data, loc))
            }
            None => None,
        }
    }

    fn maybe_is<F>(&mut self, predicate: F) -> bool
    where
        F: Fn(&Token) -> bool,
    {
        match self.tokens.peek() {
            Some((Ok(token), _)) if predicate(token) => true,
            _ => false,
        }
    }

    /// Return `Err` if could not parse nor recover immediatly
    fn try_parse<F, R, T>(&mut self, parse: F, recover_at: R) -> Result<Option<T>, Location>
    where
        F: FnOnce(&mut Self) -> Option<T>,
        R: Fn(&Token) -> bool,
    {
        match parse(self) {
            Some(r) => Ok(Some(r)),
            None => match self.sync2(recover_at) {
                Some(loc) => Err(loc),
                None => Ok(None),
            },
        }
    }

    fn eat_if(&mut self, tokens: &[Token]) -> Option<Range<usize>> {
        match self.tokens.peek() {
            Some((Ok(tok), range)) if tokens.contains(&tok) => {
                let range = range.clone();
                self.tokens.next();
                Some(range)
            }
            _ => None,
        }
    }

    fn expect(&mut self, token: Token) -> Range<usize> {
        match self.tokens.peek() {
            Some((Ok(tok), r)) if tok == &token => self.eat(&[token]),
            _ => self.recover_at(&[token]),
        }
    }

    fn expect_either(&mut self, tokens: &[Token]) {
        match self.tokens.peek() {
            Some((Ok(tok), r)) if tokens.contains(tok) => {}
            _ => {
                self.recover_before(tokens, &[]);
            }
        }
    }

    /// Eat the next token if it passes the given test.
    ///
    /// If the test is passed, this function returns `Ok((token, token_range))`.
    ///
    /// If the test doesn't pass, tokens will be consumed until either:
    /// - a token that pass the test is found
    /// - a 'sync' token is found (see `sync` parameter) (it is not consumed)
    /// - the end of the file is reached
    /// Then the function returns `Err(skipped_range)`
    ///
    /// This method does not push any diagnostic by itself, this should be handled by the calling method.
    fn better_expect<F, T>(
        &mut self,
        test: F,
        sync: &[Token],
    ) -> Result<(T, Range<usize>), Range<usize>>
    where
        F: Fn(&Token) -> Option<T>,
    {
        match self.tokens.peek() {
            Some((Ok(token), range)) => match test(token) {
                Some(data) => {
                    let range = range.clone();
                    self.tokens.next();
                    return Ok((data, range));
                }
                None => {}
            },
            Some(_) => {}
            None => return Err(self.next_range()),
        }

        let mut range = self
            .tokens
            .peek()
            .map(|token| token.1.clone())
            .unwrap_or(self.src.len()..self.src.len());

        while let Some(token) = &self.tokens.peek() {
            match token {
                (Ok(t), r) if test(t).is_some() || sync.contains(t) => {
                    break;
                }
                (_, r) => {
                    range.end = r.end;
                    self.tokens.next();
                }
            }
        }
        Err(range)
    }

    fn recover_before(&mut self, tokens: &[Token], sync: &[Token]) -> Range<usize> {
        let mut range = self
            .tokens
            .peek()
            .map(|token| token.1.clone())
            .unwrap_or(self.src.len()..self.src.len());
        while let Some(token) = &self.tokens.peek() {
            match token {
                (Ok(t), r) if tokens.contains(t) || sync.contains(t) => {
                    break;
                }
                (_, r) => {
                    range.end = r.end;
                    self.tokens.next();
                }
            }
        }
        let error = SyntaxError::ExpectedToken {
            expected: tokens.to_vec(),
        };
        let error_loc = self.localize(range.clone()).nth_char(0);
        self.error(error, error_loc);
        range
    }

    fn recover_at(&mut self, token: &[Token]) -> Range<usize> {
        let mut range = self.recover_before(token, &[]);
        match self.tokens.next() {
            Some((_, r)) => {
                range.end = r.end;
                range
            }
            None => {
                range.end = self.src.len();
                range
            }
        }
    }

    fn sync(&mut self, before: &[Token]) -> Range<usize> {
        let mut range = self.next_range();
        while let Some(token) = &self.tokens.peek() {
            match token {
                (Ok(t), r) if before.contains(t) => {
                    break;
                }
                (_, r) => {
                    range.end = r.end;
                    self.tokens.next();
                }
            }
        }
        range
    }

    fn sync2<F>(&mut self, before: F) -> Option<Location>
    where
        F: Fn(&Token) -> bool,
    {
        let mut range = None;
        while let Some(token) = &self.tokens.peek() {
            match token {
                (Ok(t), r) if before(t) => {
                    break;
                }
                (_, got) => {
                    let got = got.clone();
                    match range {
                        Some(r) => range = Some(Location::merge(r, self.localize(got))),
                        None => range = Some(self.localize(got)),
                    }
                    self.tokens.next();
                }
            }
        }
        range
    }

    pub fn error<E>(&mut self, error: E, loc: Location)
    where
        E: Into<ParserError>,
    {
        self.diagnostics.push((error.into(), loc));
    }

    fn with_mutable_binding<F, T>(&mut self, cb: F) -> T
    where
        F: FnOnce(&mut Self) -> T,
    {
        let old = self.in_mutable_binding;
        self.in_mutable_binding = true;
        let result = cb(self);
        self.in_mutable_binding = old;
        result
    }
}
