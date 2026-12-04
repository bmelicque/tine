use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_ir as ir;

use crate::codegen::{
    statements::utils::{declare_const, declare_pat},
    utils::create_bool,
    CodeGenerator,
};

impl CodeGenerator<'_, '_> {
    pub fn handle_match_statement(&mut self, node: ir::MatchExpression) -> Vec<swc::Stmt> {
        let scrutinee = self.handle_expression(*node.scrutinee);
        let mut stmts = scrutinee.prelim_stmts;
        let scrutinee_id = self.get_temp_id();
        stmts.push(declare_const(scrutinee_id.sym.as_str(), scrutinee.expr).into());
        let arms = self.handle_match_arms(node.arms, scrutinee_id.into());
        stmts.push(arms.into());
        stmts
    }

    fn handle_match_arms(
        &mut self,
        arms: Vec<(ir::Pattern, ir::Expression)>,
        scrutinee: swc::Expr,
    ) -> swc::Stmt {
        debug_assert!(!arms.is_empty());
        let mut arms = arms.into_iter().rev();
        let last = self.handle_last_arm(arms.next().unwrap(), scrutinee.clone());
        arms.fold(last, |alt, arm| {
            self.handle_match_arm(arm, scrutinee.clone(), alt).into()
        })
    }

    fn handle_match_arm(
        &mut self,
        arm: (ir::Pattern, ir::Expression),
        scrutinee: swc::Expr,
        alt: swc::Stmt,
    ) -> swc::IfStmt {
        let result = self.handle_pattern(arm.0, scrutinee.clone());
        let test = result.test.unwrap_or(create_bool(true));
        let mut cons = self.handle_block_stmt(ir::Block::from(arm.1));
        if let Some(decl) = get_arm_decl(result.decl, scrutinee) {
            cons.stmts.insert(0, decl.into());
        }

        swc::IfStmt {
            span: DUMMY_SP,
            test: Box::new(test),
            cons: Box::new(cons.into()),
            alt: Some(Box::new(alt)),
        }
    }

    fn handle_last_arm(
        &mut self,
        arm: (ir::Pattern, ir::Expression),
        scrutinee: swc::Expr,
    ) -> swc::Stmt {
        let result = self.handle_pattern(arm.0, scrutinee.clone());
        let mut cons = self.handle_block_stmt(ir::Block::from(arm.1));
        if let Some(decl) = get_arm_decl(result.decl, scrutinee) {
            cons.stmts.insert(0, decl.into());
        }
        cons.into()
    }
}

fn get_arm_decl(decl: Option<swc::Pat>, value: swc::Expr) -> Option<swc::Decl> {
    match decl? {
        swc::Pat::Object(o) if o.props.is_empty() => None,
        decl => Some(declare_pat(decl, value)),
    }
}
