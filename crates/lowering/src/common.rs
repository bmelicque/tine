use tine_common::locations::{Locatable, Location};
use tine_ir::*;
use tine_symbols::symbols::*;

use crate::lowerer::Lowerer;

fn needs_caching(expr: &Expression) -> bool {
    use Expression::*;
    match expr {
        Identifier(_) | This(_) => false,
        Member(m) => m.object.as_ref().map_or(false, |o| needs_caching(o)),
        _ => true,
    }
}

pub enum Access {
    Member((Location, MemberSymbolId)),
    Index(Location, usize),
}

pub fn call_parts(
    self_: &Lowerer,
    variant: VariantSymbolId,
    args: Vec<Pattern>,
) -> Vec<(Pattern, Access)> {
    let members = &self_.get_symbol(variant).body;
    args.into_iter()
        .zip(members)
        .map(|(element, &member)| {
            let loc = element.loc();
            (element, Access::Member((loc, member)))
        })
        .collect()
}

pub fn tuple_parts<P: Locatable>(elements: Vec<P>) -> Vec<(P, Access)> {
    elements
        .into_iter()
        .enumerate()
        .map(|(i, element)| {
            let loc = element.loc();
            (element, Access::Index(loc, i))
        })
        .collect()
}

impl Lowerer {
    pub fn lower_destructuring<P>(
        &mut self,
        value: Expression,
        parts: Vec<(P, Access)>,
        mut lower_part: impl FnMut(&mut Lowerer, P, Expression) -> Vec<Statement>,
    ) -> Vec<Statement> {
        let (mut stmts, value) = self.maybe_get_temp_decl(value, parts.len());

        for (sub_pattern, access) in parts {
            let extracted = self.extract(&value, access);
            stmts.extend(lower_part(self, sub_pattern, extracted));
        }

        stmts
    }

    pub fn declare_temporary_variable(
        &mut self,
        init: Expression,
    ) -> (VariableDeclaration, Identifier) {
        let loc = init.loc();
        let ty = init.ty();
        let name = format!("${}", self.generate_id());
        let dependencies = self
            .dependencies(&init)
            .filter_map(|i| i.symbol.as_variable())
            .collect();
        let symbol = self.add_symbol::<VariableSymbolId>(VariableSymbol {
            name,
            ty,
            defined_at: loc,
            dependencies,
            ..Default::default()
        });
        let ident = Identifier {
            loc,
            ty,
            symbol: symbol.into(),
        };
        let decl = VariableDeclaration {
            loc,
            pattern: Pattern::Identifier(ident.clone()),
            value: init,
        };
        (decl, ident)
    }

    pub fn maybe_get_temp_decl(
        &mut self,
        value: Expression,
        element_count: usize,
    ) -> (Vec<Statement>, Expression) {
        let needs_temp_var = needs_caching(&value) && element_count > 1;
        if needs_temp_var {
            let (decl, ident) = self.declare_temporary_variable(value);
            (vec![Statement::from(decl)], ident.into())
        } else {
            (vec![], value)
        }
    }

    pub fn extract(&mut self, value: &Expression, access: Access) -> Expression {
        let (raw, sub) = self.get_substitutions(value.ty());
        let loc = value.loc();
        let object = Some(Box::new(value.clone()));

        match access {
            Access::Member(member) => {
                let raw_ty = self.get_symbol(member.1).ty;
                let ty = sub.apply(self.types(), raw_ty);
                MemberExpression {
                    ty,
                    loc,
                    object,
                    member,
                }
                .into()
            }
            Access::Index(index_loc, index) => {
                let raw_ty = self.get_type(raw).as_tuple().unwrap().elements[index];
                let ty = sub.apply(self.types(), raw_ty);
                IndexExpression {
                    ty,
                    loc,
                    object,
                    index: (index_loc, index),
                }
                .into()
            }
        }
    }
}
