use tine_common::locations::Locatable;
use tine_ir::*;

use crate::{
    common::{tuple_parts, Access},
    lowerer::Lowerer,
};

impl Lowerer {
    /// Lower a variable declaration to multiple declarations where the pattern is
    /// always an identifier
    pub fn lower_variable_declaration(
        &mut self,
        mut statement: VariableDeclaration,
    ) -> Vec<Statement> {
        use Pattern::*;
        statement.value = self.lower_expression(statement.value);
        match &statement.pattern {
            Boolean(_) | Call(_) | Float(_) | Integer(_) | String(_) => {
                panic!("refutable pattern should've been caught during type checking")
            }
            Identifier(_) => vec![statement.into()],
            Struct(_) => self.lower_struct_pattern_declaration(statement),
            Tuple(_) => self.lower_tuple_pattern_declaration(statement),
        }
    }

    fn lower_struct_pattern_declaration(
        &mut self,
        statement: VariableDeclaration,
    ) -> Vec<Statement> {
        let Pattern::Struct(pattern) = statement.pattern else {
            panic!("expected a struct")
        };

        let parts = pattern
            .fields
            .into_iter()
            .map(struct_pattern_field_to_part)
            .collect();

        self.lower_destructuring(statement.value, parts, declare_part)
    }

    fn lower_tuple_pattern_declaration(
        &mut self,
        statement: VariableDeclaration,
    ) -> Vec<Statement> {
        let Pattern::Tuple(pattern) = statement.pattern else {
            panic!("expected a tuple")
        };

        let parts = tuple_parts(pattern.elements);
        self.lower_destructuring(statement.value, parts, declare_part)
    }
}

pub fn struct_pattern_field_to_part(field: StructPatternField) -> (Pattern, Access) {
    let member = field
        .identifier
        .symbol
        .as_member()
        .expect("type checking should have made sure this is a member symbol");
    (
        field.pattern,
        Access::Member((field.identifier.loc, member)),
    )
}

fn declare_part(self_: &mut Lowerer, pattern: Pattern, value: Expression) -> Vec<Statement> {
    let statement = VariableDeclaration {
        loc: pattern.loc(),
        pattern,
        value,
    };
    self_.lower_variable_declaration(statement)
}
