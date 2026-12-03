use tine_ast::{self as ast, Identifier, ParamBinder};
use tine_common::{
    diagnostics::DiagnosticKind,
    locations::{maybe_vec_loc, Locatable, Location},
};

use crate::{tokens::Token, Parser};

pub(super) struct TypeName {
    pub name: ast::Identifier,
    pub params: Option<Vec<ast::ParamBinder>>,
    pub loc: Location,
}
impl Locatable for TypeName {
    fn loc(&self) -> Location {
        self.loc
    }
}

impl Parser<'_> {
    pub(crate) fn maybe_parse_name<R>(&mut self, recover_at: R) -> Option<ast::Identifier>
    where
        R: Fn(&Token) -> bool,
    {
        let name_result = self.try_parse(
            |self_| {
                let (text, loc) = self_.maybe_eat(|t| t.identifier().map(|s| s.to_owned()))?;
                Some(ast::Identifier { text, loc })
            },
            recover_at,
        );

        match name_result {
            Ok(Some(name)) => Some(name),
            Ok(None) => {
                let loc = self.next_loc();
                self.error(DiagnosticKind::MissingName, loc);
                None
            }
            Err(loc) => {
                self.error(DiagnosticKind::MissingName, loc);
                None
            }
        }
    }

    /// Tries to parse a type name with its params.
    ///
    /// If there is no identifier, it will report a missing name error.
    ///
    /// If there is an identifier, returns `Ok(Some(..))`.
    /// If there is no identifier but the next expected token, returns `Ok(None)`.
    /// If there is no identifier and the next token is not in the expected list, returns `Err(..)`.
    pub(super) fn parse_type_name(&mut self, then: &[Token]) -> Result<Option<TypeName>, ()> {
        let name = match self.tokens.peek() {
            Some((Ok(Token::Ident(_)), _)) => self.parse_identifier(),
            Some((Ok(token), _)) if then.contains(token) => {
                let error_loc = self.next_loc();
                self.error(DiagnosticKind::MissingName, error_loc);
                return Ok(None);
            }
            _ => {
                let error_loc = self.next_loc();
                self.error(DiagnosticKind::MissingName, error_loc);
                return Err(());
            }
        };

        let params = self.maybe_parse_type_params();

        let loc = match &params {
            Some(_) => Location::merge(name.loc, self.next_loc().decrement()),
            None => name.loc,
        };

        Ok(Some(TypeName { name, params, loc }))
    }

    pub fn maybe_parse_type_params(&mut self) -> Option<Vec<ParamBinder>> {
        self.maybe_eat(|t| t.lt())?;

        let binders = self.parse_list(
            |self_| self_.parse_param_binder(),
            Token::Comma,
            &[Token::Gt, Token::LBrace],
        );

        self.expect(Token::Gt);

        Some(binders)
    }

    pub fn parse_param_binder(&mut self) -> Option<ParamBinder> {
        let identifier = self.maybe_parse_identifier()?;

        let Some((_, colon_loc)) = self.maybe_eat(|t| t.colon()) else {
            return Some(identifier.into());
        };

        let constraints = self.parse_param_constraints();
        let last_loc = constraints.as_ref().and_then(|c| c.last()).map(|i| i.loc);
        let loc = maybe_vec_loc(&[Some(identifier.loc), Some(colon_loc), last_loc]).unwrap();
        Some(ParamBinder {
            loc,
            param: identifier,
            constraints,
        })
    }

    fn parse_param_constraints(&mut self) -> Option<Vec<Identifier>> {
        Some(self.parse_list(
            |self_| self_.maybe_parse_identifier(),
            Token::And,
            &[Token::Comma, Token::LBrace],
        ))
    }
}
