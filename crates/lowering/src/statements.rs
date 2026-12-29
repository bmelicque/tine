use tine_ir::*;

use crate::lowerer::Lowerer;

impl Lowerer {
    pub fn lower_statement(&mut self, statement: Statement) -> Vec<Statement> {
        use Statement::*;
        match statement {
            Assignment(statement) => self.lower_assignment(statement),
            Break(statement) => vec![self.lower_break_statement(statement).into()],
            Continue(statement) => vec![statement.into()],
            Enum(statement) => vec![statement.into()],
            Expression(expression) => vec![self.lower_expression(expression).into()],
            Function(statement) => vec![self.lower_function_definition(statement).into()],
            Method(statement) => vec![self.lower_method_definition(statement).into()],
            Return(statement) => vec![self.lower_return_statement(statement).into()],
            Struct(statement) => vec![statement.into()],
            Use(statement) => vec![statement.into()],
            Variable(statement) => self.lower_variable_declaration(statement),
        }
    }

    fn lower_break_statement(&mut self, mut statement: BreakStatement) -> BreakStatement {
        statement.expression = statement
            .expression
            .map(|e| Box::new(self.lower_expression(*e)));
        statement
    }

    fn lower_function_definition(
        &mut self,
        mut definition: FunctionDefinition,
    ) -> FunctionDefinition {
        definition.body = self.lower_block(definition.body);
        definition
    }

    fn lower_method_definition(&mut self, mut definition: MethodDefinition) -> MethodDefinition {
        definition.body = self.lower_block(definition.body);
        definition
    }

    fn lower_return_statement(&mut self, mut statement: ReturnStatement) -> ReturnStatement {
        statement.expression = statement
            .expression
            .map(|e| Box::new(self.lower_expression(*e)));
        statement
    }
}
