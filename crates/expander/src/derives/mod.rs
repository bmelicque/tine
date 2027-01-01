mod common;
mod eq;
mod from_json;
mod hash;

use tine_ast::*;

use crate::{diagnostics::ExpanderError, expander::Expander};

impl Expander {
    pub fn derive_struct(
        &mut self,
        derived_traits: Option<Vec<Identifier>>,
        node: &StructDefinition,
    ) -> Vec<Implementation> {
        let Some(traits) = derived_traits else {
            return vec![];
        };

        traits
            .into_iter()
            .filter_map(|arg| match arg.as_str() {
                "Eq" => Some(eq::derive_struct(node, arg.loc)),
                "FromJson" => from_json::derive_struct(self, node, arg.loc),
                "Hash" => Some(hash::derive_struct(node, arg.loc)),
                name => {
                    let macro_name = name.to_string();
                    self.error(arg.loc, ExpanderError::UnknownDeriveMacro { macro_name });
                    None
                }
            })
            .collect::<Vec<_>>()
    }

    pub fn derive_enum(
        &mut self,
        derived_traits: Option<Vec<Identifier>>,
        node: &EnumDefinition,
    ) -> Vec<Implementation> {
        let Some(traits) = derived_traits else {
            return vec![];
        };

        traits
            .into_iter()
            .filter_map(|arg| match arg.as_str() {
                "Eq" => Some(eq::derive_enum(node, arg.loc)),
                "FromJson" => {
                    let macro_name = "FromJson".to_string();
                    let to = "enums".to_string();
                    let error = ExpanderError::DeriveMacroDoesNotApply { macro_name, to };
                    self.error(arg.loc, error);
                    None
                }
                "Hash" => Some(hash::derive_enum(node, arg.loc)),
                name => {
                    let macro_name = name.to_string();
                    self.error(arg.loc, ExpanderError::UnknownDeriveMacro { macro_name });
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}
