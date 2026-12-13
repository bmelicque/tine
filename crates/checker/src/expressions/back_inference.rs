use tine_ir as ir;

use crate::TypeChecker;

const ERROR: &str =
    "`infer_back` should only be called when all type placeholder have been resolved";

impl TypeChecker {
    pub(super) fn infer_back_expression(&mut self, expr: &mut ir::Expression) {
        use ir::Expression::*;
        match expr {
            Array(expr) => self.infer_back_array_expression(expr),
            Binary(expr) => self.infer_back_binary_expression(expr),
            BooleanLiteral(_) => {}
            Block(expr) => self.infer_back_block_expression(expr),
            Call(expr) => self.infer_back_call_expression(expr),
            Element(expr) => self.infer_back_element_expression(expr),
            FloatLiteral(_) => {}
            For(expr) => self.infer_back_for_expression(expr),
            ForIn(expr) => self.infer_back_for_in_expression(expr),
            Function(expr) => self.infer_back_function_expression(expr),
            Identifier(expr) => self.infer_back_identifier(expr),
            If(expr) => self.infer_back_if_expression(expr),
            Index(expr) => self.infer_back_index_expression(expr),
            IntLiteral(_) => {}
            IntrinsicCall(expr) => self.infer_back_intrinsic_call(expr),
            IntrinsicConstruct(expr) => self.infer_back_intrinsic_construct(expr),
            Match(expr) => self.infer_back_match_expression(expr),
            Member(expr) => self.infer_back_member_expression(expr),
            Method(expr) => self.infer_back_method_expression(expr),
            StringLiteral(_) => {}
            Struct(expr) => self.infer_back_struct_expression(expr),
            This(_) => {}
            Tuple(expr) => self.infer_back_tuple_expression(expr),
            TypeMatch(_) => {}
            Unary(expr) => self.infer_back_unary_expression(expr),
        }
    }
    fn infer_back_expression_option(&mut self, expr: Option<&mut ir::Expression>) {
        match expr {
            Some(expr) => self.infer_back_expression(expr),
            None => {}
        }
    }

    fn infer_back_array_expression(&mut self, expr: &mut ir::ArrayExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        for element in &mut expr.elements {
            self.infer_back_expression(element);
        }
    }

    fn infer_back_binary_expression(&mut self, expr: &mut ir::BinaryExpression) {
        self.infer_back_expression(&mut expr.left);
        self.infer_back_expression(&mut expr.right);
    }

    fn infer_back_block_expression(&mut self, expr: &mut ir::Block) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        for statement in &mut expr.statements {
            self.infer_back_statement(statement)
        }
    }

    fn infer_back_call_expression(&mut self, expr: &mut ir::CallExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression(&mut expr.callee);
        for arg in &mut expr.args {
            self.infer_back_expression(arg);
        }
    }

    fn infer_back_element_expression(&mut self, expr: &mut ir::ElementExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        for attribute in &mut expr.attributes {
            self.infer_back_expression(&mut attribute.value);
        }
        for child in &mut expr.children {
            self.infer_back_expression(child)
        }
    }

    fn infer_back_for_expression(&mut self, expr: &mut ir::ForExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression_option(expr.condition.as_deref_mut());
        self.infer_back_block_expression(&mut expr.body);
    }

    fn infer_back_for_in_expression(&mut self, expr: &mut ir::ForInExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression(&mut expr.iterable);
        self.infer_back_block_expression(&mut expr.body);
    }

    fn infer_back_function_expression(&mut self, expr: &mut ir::FunctionExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        // TODO: update all symbol types
        self.infer_back_block_expression(&mut expr.body);
    }

    fn infer_back_identifier(&mut self, expr: &mut ir::Identifier) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
    }

    fn infer_back_if_expression(&mut self, expr: &mut ir::IfExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression(&mut expr.condition);
        self.infer_back_block_expression(&mut expr.consequent);
        if let Some(expr) = &mut expr.alternate {
            self.infer_back_block_expression(expr);
        }
    }

    fn infer_back_index_expression(&mut self, expr: &mut ir::IndexExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression_option(expr.object.as_deref_mut());
    }

    fn infer_back_intrinsic_call(&mut self, expr: &mut ir::IntrinsicCall) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        for arg in &mut expr.args {
            self.infer_back_expression(arg);
        }
    }

    fn infer_back_intrinsic_construct(&mut self, expr: &mut ir::IntrinsicConstruct) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        for field in &mut expr.fields {
            self.infer_back_expression(&mut field.value);
        }
    }

    fn infer_back_match_expression(&mut self, expr: &mut ir::MatchExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression(&mut expr.scrutinee);
        for arm in &mut expr.arms {
            self.infer_back_pattern(&mut arm.0);
            self.infer_back_expression(&mut arm.1);
        }
    }

    fn infer_back_member_expression(&mut self, expr: &mut ir::MemberExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression_option(expr.object.as_deref_mut());
    }

    fn infer_back_method_expression(&mut self, expr: &mut ir::MethodExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression_option(expr.host.as_deref_mut());
        if let Some(args) = &mut expr.args {
            for arg in args {
                self.infer_back_expression(arg);
            }
        }
    }

    fn infer_back_struct_expression(&mut self, expr: &mut ir::StructExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        for field in &mut expr.fields {
            self.infer_back_expression(&mut field.value);
        }
    }

    fn infer_back_tuple_expression(&mut self, expr: &mut ir::TupleExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        for element in &mut expr.elements {
            self.infer_back_expression(element);
        }
    }

    fn infer_back_unary_expression(&mut self, expr: &mut ir::UnaryExpression) {
        expr.ty = self.types.infer(expr.ty).expect(ERROR);
        self.infer_back_expression(&mut expr.operand);
    }

    /**
     * STATEMENTS
     */
    fn infer_back_statement(&mut self, stmt: &mut ir::Statement) {
        use ir::Statement::*;
        match stmt {
            Assignment(stmt) => self.infer_back_expression(&mut stmt.value),
            Break(stmt) => self.infer_back_expression_option(stmt.expression.as_deref_mut()),
            Continue(_) => {}
            Enum(_) => {}
            Expression(e) => self.infer_back_expression(e),
            Function(stmt) => self.infer_back_function_definition(stmt),
            Method(stmt) => self.infer_back_method_definition(stmt),
            Return(stmt) => self.infer_back_expression_option(stmt.expression.as_deref_mut()),
            Struct(_) => {}
            Use(_) => {}
            Variable(stmt) => self.infer_back_expression(&mut stmt.value),
        }
    }

    fn infer_back_function_definition(&mut self, stmt: &mut ir::FunctionDefinition) {
        // TODO: update all symbol types
        self.infer_back_block_expression(&mut stmt.body);
    }

    fn infer_back_method_definition(&mut self, stmt: &mut ir::MethodDefinition) {
        // TODO: update all symbol types
        self.infer_back_block_expression(&mut stmt.body);
    }

    /**
     * PATTERNS
     */
    fn infer_back_pattern(&mut self, pat: &mut ir::Pattern) {
        use ir::Pattern::*;
        match pat {
            Boolean(_) | Integer(_) | Float(_) | String(_) => {}
            Call(pat) => self.infer_back_call_pattern(pat),
            Identifier(pat) => self.infer_back_identifier(pat),
            Struct(pat) => self.infer_back_struct_pattern(pat),
            Tuple(pat) => self.infer_back_tuple_pattern(pat),
        }
    }

    fn infer_back_call_pattern(&mut self, pat: &mut ir::CallPattern) {
        pat.ty = self.types.infer(pat.ty).expect(ERROR);
        for arg in &mut pat.arguments {
            self.infer_back_pattern(arg);
        }
    }

    fn infer_back_struct_pattern(&mut self, pat: &mut ir::StructPattern) {
        pat.ty = self.types.infer(pat.ty).expect(ERROR);
        for field in &mut pat.fields {
            self.infer_back_pattern(&mut field.pattern);
        }
    }

    fn infer_back_tuple_pattern(&mut self, pat: &mut ir::TuplePattern) {
        pat.ty = self.types.infer(pat.ty).expect(ERROR);
        for element in &mut pat.elements {
            self.infer_back_pattern(element);
        }
    }
}
