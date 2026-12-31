mod common;
mod eq;
mod from_json;
mod hash;

use tine_ast::*;
use tine_common::diagnostics::DiagnosticKind;

use crate::expander::Expander;

impl Expander {
    pub fn derive_struct(
        &mut self,
        callee: Identifier,
        derived_traits: Option<Vec<Identifier>>,
        node: &StructDefinition,
    ) -> Vec<Implementation> {
        let Some(traits) = derived_traits else {
            self.error(callee.loc, DiagnosticKind::MissingArguments);
            return vec![];
        };

        traits
            .into_iter()
            .filter_map(|arg| match arg.as_str() {
                "Eq" => Some(eq::derive_struct(node, arg.loc)),
                "FromJson" => from_json::derive_struct(self, node, arg.loc),
                "Hash" => Some(hash::derive_struct(node, arg.loc)),
                _ => {
                    self.error(arg.loc, DiagnosticKind::UnknownDeriveArgument);
                    None
                }
            })
            .collect::<Vec<_>>()
    }

    pub fn derive_enum(
        &mut self,
        callee: Identifier,
        derived_traits: Option<Vec<Identifier>>,
        node: &EnumDefinition,
    ) -> Vec<Implementation> {
        let Some(traits) = derived_traits else {
            self.error(callee.loc, DiagnosticKind::MissingArguments);
            return vec![];
        };

        traits
            .into_iter()
            .filter_map(|arg| match arg.as_str() {
                "Eq" => Some(eq::derive_enum(node, arg.loc)),
                "Hash" => Some(hash::derive_enum(node, arg.loc)),
                _ => {
                    self.error(arg.loc, DiagnosticKind::UnknownDeriveArgument);
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}
