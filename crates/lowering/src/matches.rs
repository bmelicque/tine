//! Lowering `match` expressions to `if` / `else`.

use tine_common::locations::{Locatable, Location};
use tine_ir::*;
use tine_types::{store::TypeStore, types::TypeId};

use crate::{
    common::{call_parts, tuple_parts, Access},
    lowerer::Lowerer,
    variables::struct_pattern_field_to_part,
};

impl Lowerer {
    // ---------------------------------------------------------------------------
    // Entry point
    // ---------------------------------------------------------------------------
    pub fn lower_match_expression(&mut self, m: MatchExpression) -> Vec<Statement> {
        let (tmp_decl, tmp_ident) = self.declare_temporary_variable(*m.scrutinee);
        let value = Expression::from(tmp_ident);

        let arms: Vec<LoweredArm> = m
            .arms
            .into_iter()
            .map(|arm| self.lower_match_arm(arm, value.clone(), m.ty))
            .collect();

        let expr = arms.into_iter().rev().fold(None, arm_folder).unwrap();
        vec![tmp_decl.into(), expr.into()]
    }

    fn lower_match_arm(
        &mut self,
        arm: (Pattern, Expression),
        value: Expression,
        ty: TypeId,
    ) -> LoweredArm {
        let loc = Location::merge(arm.0.loc(), arm.1.loc());
        let mut lowered = Lowered::default();
        self.lower_refutable(arm.0, value.clone(), &mut lowered);
        let body = Block::from(self.lower_expression(arm.1)).statements;
        LoweredArm {
            loc,
            ty,
            lowered,
            body,
        }
    }

    /// Invariant: `value` is always pure and cheap (identifier or path `a.0.b`),
    /// we can always duplicate it without using a temporary variable.
    fn lower_refutable(&mut self, pattern: Pattern, value: Expression, out: &mut Lowered) {
        match pattern {
            Pattern::Identifier(_) => out.bindings.push(Statement::Variable(VariableDeclaration {
                loc: pattern.loc(),
                pattern,
                value,
            })),

            Pattern::Boolean(_) | Pattern::Integer(_) | Pattern::Float(_) | Pattern::String(_) => {
                out.tests.push(literal_equals(value, pattern));
            }

            Pattern::Call(call) => {
                out.tests.push(match_type(&value, &call));
                let parts = call_parts(self, call.callee.1, call.arguments);
                self.descend(parts, value, out);
            }

            Pattern::Struct(pattern) => {
                let parts = pattern
                    .fields
                    .into_iter()
                    .map(struct_pattern_field_to_part)
                    .collect();
                self.descend(parts, value, out);
            }

            Pattern::Tuple(pattern) => self.descend(tuple_parts(pattern.elements), value, out),
        }
    }

    fn descend(&mut self, parts: Vec<(Pattern, Access)>, value: Expression, out: &mut Lowered) {
        for (sub_pattern, access) in parts {
            let extracted = self.extract(&value, access);
            self.lower_refutable(sub_pattern, extracted, out);
        }
    }
}

// ---------------------------------------------------------------------------
// Intermediate representation
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Lowered {
    /// Conditions, from outer to inner
    tests: Vec<Expression>,
    /// Bindings to emit after the tests
    bindings: Vec<Statement>,
}

struct LoweredArm {
    loc: Location,
    ty: TypeId,
    lowered: Lowered,
    body: Vec<Statement>,
}

fn arm_folder(expr: Option<Expression>, arm: LoweredArm) -> Option<Expression> {
    let Lowered { tests, bindings } = arm.lowered;

    let body = Block {
        ty: arm.ty,
        loc: arm.loc,
        statements: vec![bindings, arm.body].concat(),
    };

    let condition = and_all(tests);

    match (expr, condition) {
        (None, _) | (_, None) => Some(Expression::from(body)),
        (Some(alternate), Some(condition)) => Some(Expression::If(IfExpression {
            loc: arm.loc,
            ty: arm.ty,
            condition: Box::new(condition),
            consequent: body,
            alternate: Some(alternate.into()),
        })),
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn and_all(tests: Vec<Expression>) -> Option<Expression> {
    tests.into_iter().reduce(|a, b| binary_and(a, b))
}

fn binary_and(left: Expression, right: Expression) -> Expression {
    Expression::Binary(BinaryExpression {
        ty: TypeStore::BOOLEAN,
        loc: Location::merge(left.loc(), right.loc()),
        left: Box::new(left),
        right: Box::new(right),
        op: BinaryOperator::LAnd,
    })
}

fn match_type(value: &Expression, call: &CallPattern) -> Expression {
    Expression::TypeMatch(TypeMatch {
        loc: call.loc,
        expr: Box::new(value.clone()),
        variant: call.callee.1,
    })
}

fn literal_equals(value: Expression, literal: Pattern) -> Expression {
    let literal = match literal {
        Pattern::Boolean(b) => Expression::from(b),
        Pattern::Integer(i) => Expression::from(i),
        Pattern::Float(f) => Expression::from(f),
        Pattern::String(s) => Expression::from(s),
        _ => panic!(),
    };
    Expression::Binary(BinaryExpression {
        ty: TypeStore::BOOLEAN,
        loc: literal.loc(),
        left: Box::new(value),
        right: Box::new(literal),
        op: BinaryOperator::EqEq,
    })
}
