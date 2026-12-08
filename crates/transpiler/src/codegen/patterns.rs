use swc_ecma_ast as swc;
use tine_ir as ir;

use crate::codegen::{utils::safe_ident_from_str, CodeGenerator};

impl CodeGenerator<'_, '_> {
    pub fn handle_pattern(&mut self, pattern: ir::Pattern) -> swc::Pat {
        use ir::Pattern::*;
        match pattern {
            Identifier(p) => self.handle_identifier_pattern(p),
            _ => panic!("all patterns but identifiers should've been removed during lowering"),
        }
    }

    fn handle_identifier_pattern(&mut self, pattern: ir::Identifier) -> swc::Pat {
        let name = self.symbols.get_symbol(pattern.symbol).name();
        safe_ident_from_str(name).into()
    }
}
