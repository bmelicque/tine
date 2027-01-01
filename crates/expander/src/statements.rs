use tine_ast::*;

use crate::{diagnostics::ExpanderError, expander::Expander};

impl Expander {
    pub fn expand_statement(&mut self, node: Statement) -> Vec<Statement> {
        use Statement::*;
        match node {
            Assignment(mut a) => {
                a.value = a.value.map(|v| self.expand_expression(v));
                vec![Assignment(a)]
            }
            Break(mut b) => {
                b.value = b.value.map(|v| Box::new(self.expand_expression(*v)));
                vec![Break(b)]
            }
            Enum(e) => self.expand_enum_def(e),
            Expression(mut e) => {
                e.expression = self.expand_expression(*e.expression).into();
                vec![Expression(e)]
            }
            Function(mut f) => {
                f.definition = self.expand_function(f.definition);
                vec![Function(f)]
            }
            Implementation(i) => vec![self.expand_implementation(i).into()],
            Return(mut r) => {
                r.value = r.value.map(|v| Box::new(self.expand_expression(*v)));
                vec![Return(r)]
            }
            StructDefinition(s) => self.expand_struct_def(s),
            VariableDeclaration(mut v) => {
                v.value = v.value.map(|v| self.expand_expression(v));
                vec![VariableDeclaration(v)]
            }
            no_expand => vec![no_expand],
        }
    }

    fn expand_implementation(&mut self, mut node: Implementation) -> Implementation {
        node.body = node.body.map(|mut b| {
            b.items = b
                .items
                .into_iter()
                .map(|i| self.expand_method_definition(i))
                .collect();
            b
        });
        node
    }

    fn expand_method_definition(&mut self, mut node: MethodDefinition) -> MethodDefinition {
        node.body = node.body.map(|b| Box::new(self.expand_expression(*b)));
        node.into()
    }

    fn expand_struct_def(&mut self, node: StructDefinition) -> Vec<Statement> {
        let Some(meta) = &node.meta else {
            return vec![node.into()];
        };

        let mut items = meta
            .into_iter()
            .filter_map(|m| Some((m.name.clone()?, m.args.clone())))
            .flat_map(|(n, args)| match n.as_str() {
                "derive" => self.derive_struct(args, &node),
                name => {
                    let attribute_name = name.to_string();
                    self.error(n.loc, ExpanderError::UnknownAttribute { attribute_name });
                    vec![]
                }
            })
            .map(Into::into)
            .collect::<Vec<Statement>>();
        items.insert(0, node.into());

        items
    }

    fn expand_enum_def(&mut self, node: EnumDefinition) -> Vec<Statement> {
        let Some(meta) = &node.meta else {
            return vec![node.into()];
        };

        let mut items = meta
            .into_iter()
            .filter_map(|m| Some((m.name.clone()?, m.args.clone())))
            .flat_map(|(n, args)| match n.as_str() {
                "derive" => self.derive_enum(args, &node),
                name => {
                    let attribute_name = name.to_string();
                    self.error(n.loc, ExpanderError::UnknownAttribute { attribute_name });
                    vec![]
                }
            })
            .map(Into::into)
            .collect::<Vec<_>>();
        items.insert(0, node.into());

        items
    }
}
