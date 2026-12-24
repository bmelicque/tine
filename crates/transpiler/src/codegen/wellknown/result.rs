use tine_symbols::{symbols::*, table::SymbolTable};

use crate::codegen::wellknown::option::maybe_wrap_option;

use super::WellknownSymbols;

impl WellknownSymbols {
    pub fn result(&mut self, symbols: &SymbolTable) {
        let result_symbol_id = symbols
            .find_id::<EnumSymbolId, _>(|s| s.name == "Result")
            .expect("expected `Result` symbol to exist");
        let result_symbol = symbols.get(result_symbol_id);

        self.register_method(symbols, &result_symbol.methods, "asOk", maybe_wrap_option);
        self.register_method(
            symbols,
            &result_symbol.methods,
            "asError",
            maybe_wrap_option,
        );
    }
}
