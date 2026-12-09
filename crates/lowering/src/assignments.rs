use tine_common::locations::Locatable;
use tine_ir::*;

use crate::{
    common::{tuple_parts, Access},
    lowerer::Lowerer,
};

impl Lowerer {
    pub fn lower_assignment(&mut self, mut statement: Assignment) -> Vec<Statement> {
        use Expression::*;
        statement.value = self.lower_expression(statement.value);
        match &statement.pattern {
            Identifier(_) | Member(_) | This(_) => vec![statement.into()],
            Unary(expr) if expr.operator == UnaryOperator::Star => {
                vec![statement.into()]
            }
            Struct(_) => self.lower_assignment_to_struct(statement),
            Tuple(_) => self.lower_assignment_to_tuple(statement),
            _ => panic!(),
        }
    }
    fn lower_assignment_to_struct(&mut self, assignment: Assignment) -> Vec<Statement> {
        let Expression::Struct(pattern) = assignment.pattern else {
            panic!("expected a struct")
        };

        let parts = pattern
            .fields
            .into_iter()
            .map(|field| (field.value, Access::Member(field.name)))
            .collect();

        self.lower_destructuring(assignment.value, parts, assign_part)
    }

    fn lower_assignment_to_tuple(&mut self, assignment: Assignment) -> Vec<Statement> {
        let Expression::Tuple(pattern) = assignment.pattern else {
            panic!("expected a tuple")
        };

        let parts = tuple_parts(pattern.elements);
        self.lower_destructuring(assignment.value, parts, assign_part)
    }
}

fn assign_part(self_: &mut Lowerer, target: Expression, value: Expression) -> Vec<Statement> {
    let statement = Assignment {
        loc: target.loc(),
        pattern: target,
        operator: AssignOperator::Assign,
        value,
    };
    self_.lower_assignment(statement)
}
