mod assignments;
mod common;
mod expressions;
mod lowerer;
mod matches;
mod statements;
mod variables;

use std::collections::HashMap;

use tine_checker::CheckProjectResult;
use tine_ir::*;
use tine_symbols::table::SymbolTable;
use tine_types::store::TypeStore;

use crate::lowerer::Lowerer;
pub use crate::lowerer::LoweringResult;

pub fn lower_project(project: CheckProjectResult) -> CheckProjectResult {
    let mut types = project.types;
    let mut symbols = project.symbols;

    let mut ir = HashMap::with_capacity(project.ir.capacity());
    for (id, program) in project.ir {
        let result = lower_program(program, types, symbols);
        types = result.types;
        symbols = result.symbols;
        ir.insert(id, result.program);
    }

    CheckProjectResult {
        names: project.names,
        ids: project.ids,
        sources: project.sources,
        ir,
        types,
        symbols,
        diagnostics: project.diagnostics,
    }
}

pub fn lower_program(program: Program, types: TypeStore, symbols: SymbolTable) -> LoweringResult {
    let lowerer = Lowerer::new(types, symbols);
    lowerer.lower_program(program)
}
