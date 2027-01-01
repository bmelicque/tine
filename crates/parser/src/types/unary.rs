use tine_ast::*;
use tine_common::locations::{Locatable, Location};

use crate::{diagnostics::SyntaxError, tokens::Token, Parser};

impl Parser<'_> {
    pub fn parse_unary_type(&mut self) -> Option<Type> {
        let mut ty = self.parse_atomic_type();
        while let Some((Ok(token), _)) = self.tokens.peek() {
            ty = match token {
                Token::LBracket => Some(self.parse_array_type(ty).into()),
                Token::QMark => Some(self.parse_option_type(ty).into()),
                _ => break,
            }
        }
        ty
    }

    fn parse_array_type(&mut self, element: Option<Type>) -> ArrayType {
        if element.is_none() {
            let loc = self.next_loc();
            self.error(SyntaxError::ExpectedType, loc);
        }
        let a = self.parse_array();
        if !a.elements.is_empty() {
            let expected = vec![Token::RBracket];
            self.error(SyntaxError::ExpectedToken { expected }, a.loc);
        }
        let loc = element
            .as_ref()
            .map_or(a.loc, |t| Location::merge(t.loc(), a.loc));
        ArrayType {
            loc,
            element: element.map(Box::new),
        }
    }

    fn parse_option_type(&mut self, element: Option<Type>) -> OptionType {
        OptionType {
            loc: self.unary_type_loc(&element),
            base: element.map(Box::new),
        }
    }

    fn unary_type_loc(&mut self, inner: &Option<Type>) -> Location {
        let r = self.tokens.next().unwrap().1;
        let end = self.localize(r);
        match inner {
            Some(i) => Location::merge(i.loc(), end),
            None => end,
        }
    }
}
