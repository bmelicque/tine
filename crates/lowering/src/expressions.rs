use tine_ir::*;

use crate::lowerer::Lowerer;

impl Lowerer {
    pub fn lower_expression(&mut self, expression: Expression) -> Expression {
        use Expression::*;
        match expression {
            Array(expr) => self.lower_array_expression(expr).into(),
            Binary(expr) => self.lower_binary_expression(expr).into(),
            BooleanLiteral(expr) => expr.into(),
            Block(expr) => self.lower_block(expr).into(),
            Call(expr) => self.lower_call_expression(expr).into(),
            Element(expr) => self.lower_element_expression(expr).into(),
            FloatLiteral(expr) => expr.into(),
            For(expr) => self.lower_for_expression(expr).into(),
            ForIn(expr) => self.lower_for_in_expression(expr).into(),
            Function(expr) => self.lower_function_expression(expr).into(),
            Identifier(expr) => expr.into(),
            If(expr) => self.lower_if_expression(expr).into(),
            Index(expr) => self.lower_index_expression(expr).into(),
            IntLiteral(expr) => expr.into(),
            IntrinsicCall(expr) => self.lower_intrinsic_call(expr).into(),
            IntrinsicConstruct(expr) => self.lower_intrinsic_construct(expr).into(),
            Match(expr) => {
                let ty = expr.ty;
                let loc = expr.loc;
                let statements = self.lower_match_expression(expr);
                Block(tine_ir::Block {
                    ty,
                    loc,
                    statements,
                })
            }
            Member(expr) => self.lower_member_expression(expr).into(),
            Method(expr) => self.lower_method_expression(expr).into(),
            StringLiteral(expr) => expr.into(),
            Struct(expr) => self.lower_struct_expression(expr).into(),
            This(expr) => expr.into(),
            Tuple(expr) => self.lower_tuple_expression(expr).into(),
            TypeMatch(expr) => self.lower_type_match(expr).into(),
            Unary(expr) => self.lower_unary_expression(expr).into(),
        }
    }

    fn lower_array_expression(&mut self, mut expression: ArrayExpression) -> ArrayExpression {
        expression.elements = expression
            .elements
            .into_iter()
            .map(|e| self.lower_expression(e))
            .collect();
        expression
    }

    fn lower_binary_expression(&mut self, mut expression: BinaryExpression) -> BinaryExpression {
        expression.left = Box::new(self.lower_expression(*expression.left));
        expression.right = Box::new(self.lower_expression(*expression.right));
        expression
    }

    pub fn lower_block(&mut self, mut block: Block) -> Block {
        block.statements = block
            .statements
            .into_iter()
            .flat_map(|s| self.lower_statement(s))
            .collect();
        block
    }

    fn lower_call_expression(&mut self, mut expression: CallExpression) -> CallExpression {
        expression.callee = Box::new(self.lower_expression(*expression.callee));
        expression.args = expression
            .args
            .into_iter()
            .map(|arg| self.lower_expression(arg))
            .collect();
        expression
    }

    fn lower_element_expression(&mut self, mut expression: ElementExpression) -> ElementExpression {
        expression.attributes = expression
            .attributes
            .into_iter()
            .map(|mut a| {
                a.value = self.lower_expression(a.value);
                a
            })
            .collect();
        expression.children = expression
            .children
            .into_iter()
            .map(|child| self.lower_expression(child))
            .collect();

        expression
    }

    fn lower_for_expression(&mut self, mut expression: ForExpression) -> ForExpression {
        expression.condition = expression
            .condition
            .map(|c| Box::new(self.lower_expression(*c)));
        expression.body = self.lower_block(expression.body);
        expression
    }

    fn lower_for_in_expression(&mut self, mut expression: ForInExpression) -> ForInExpression {
        expression.iterable = Box::new(self.lower_expression(*expression.iterable));
        expression.body = self.lower_block(expression.body);
        expression
    }

    fn lower_function_expression(
        &mut self,
        mut expression: FunctionExpression,
    ) -> FunctionExpression {
        expression.body = self.lower_block(expression.body);
        expression
    }

    fn lower_if_expression(&mut self, mut expression: IfExpression) -> IfExpression {
        expression.condition = Box::new(self.lower_expression(*expression.condition));
        expression.consequent = self.lower_block(expression.consequent);
        expression.alternate = expression.alternate.map(|a| self.lower_block(a));
        expression
    }

    fn lower_index_expression(&mut self, mut expression: IndexExpression) -> IndexExpression {
        expression.object = expression.object.map(|o| self.lower_expression(*o).into());
        expression
    }

    fn lower_intrinsic_call(&mut self, mut expression: IntrinsicCall) -> IntrinsicCall {
        expression.args = expression
            .args
            .into_iter()
            .map(|arg| self.lower_expression(arg))
            .collect();
        expression
    }

    fn lower_intrinsic_construct(
        &mut self,
        mut expression: IntrinsicConstruct,
    ) -> IntrinsicConstruct {
        expression.fields = expression
            .fields
            .into_iter()
            .map(|mut field| {
                field.value = self.lower_expression(field.value);
                field
            })
            .collect();
        expression
    }

    fn lower_member_expression(&mut self, mut expression: MemberExpression) -> MemberExpression {
        expression.object = expression.object.map(|o| self.lower_expression(*o).into());
        expression
    }

    fn lower_method_expression(&mut self, mut expression: MethodExpression) -> MethodExpression {
        expression.host = expression.host.map(|h| self.lower_expression(*h).into());
        expression.args = expression
            .args
            .into_iter()
            .flatten()
            .map(|arg| self.lower_expression(arg))
            .collect::<Vec<_>>()
            .into();
        expression
    }

    fn lower_struct_expression(&mut self, mut expression: StructExpression) -> StructExpression {
        expression.fields = expression
            .fields
            .into_iter()
            .map(|mut field| {
                field.value = self.lower_expression(field.value);
                field
            })
            .collect();
        expression
    }

    fn lower_tuple_expression(&mut self, mut expression: TupleExpression) -> TupleExpression {
        expression.elements = expression
            .elements
            .into_iter()
            .map(|e| self.lower_expression(e))
            .collect();
        expression
    }

    fn lower_type_match(&mut self, mut expression: TypeMatch) -> TypeMatch {
        expression.expr = Box::new(self.lower_expression(*expression.expr));
        expression
    }

    fn lower_unary_expression(&mut self, mut expression: UnaryExpression) -> UnaryExpression {
        expression.operand = Box::new(self.lower_expression(*expression.operand));
        expression
    }
}
