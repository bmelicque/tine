use crate::{
    codegen::{
        function_analyzer::find_params_used_as_static_hosts, utils::ident_from_str,
        wellknown::WellknownSymbols,
    },
    ownership_analyser::{analyse_program, OwnershipAction, OwnershipMap},
};
use swc_common::{sync::Lrc, SourceMap, DUMMY_SP};
use swc_ecma_ast as swc;
use tine_common::module_path::ModulePath;
use tine_ir as ir;
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::{store::TypeStore, types};

pub struct CodeGenerator<'ty, 'sym> {
    _source_map: Lrc<SourceMap>,

    pub types: &'ty TypeStore,
    pub symbols: &'sym SymbolTable,
    pub(super) wellknown: WellknownSymbols,
    ownership: OwnershipMap,
    pub(super) name: ModulePath,
    /// Should the `break` statements be converted to `return` statements.
    /// This is used when generating `for` and `for ... in` expressions, which are translated to IIFEs.
    next_temp_id: usize,

    pub kept_params: Vec<types::TypeParam>,

    // Used when replacing `break X` by `TARGET = X; break`
    pub(crate) break_target: Option<(swc::Ident, types::TypeId)>,
}

impl CodeGenerator<'_, '_> {
    pub fn new<'ty, 'sym>(
        name: ModulePath,
        types: &'ty TypeStore,
        symbols: &'sym SymbolTable,
    ) -> CodeGenerator<'ty, 'sym> {
        let mut wellknown = WellknownSymbols::default();
        wellknown.init(symbols);
        CodeGenerator {
            _source_map: Lrc::new(SourceMap::new(Default::default())),

            types,
            symbols,
            wellknown,
            ownership: OwnershipMap::default(),
            name,
            next_temp_id: 0,
            kept_params: vec![],
            break_target: None,
        }
    }

    pub fn program_to_swc_module(&mut self, ir: ir::Program) -> swc::Module {
        self.ownership = analyse_program(&ir, self.types, self.symbols);
        self.kept_params = find_params_used_as_static_hosts(&ir, &self.symbols, &self.types);
        let items: Vec<swc::ModuleItem> = ir
            .statements
            .into_iter()
            .flat_map(|item| self.item_to_swc(item))
            .collect();

        let internals_import =
            swc::ModuleItem::ModuleDecl(swc::ModuleDecl::Import(swc::ImportDecl {
                span: DUMMY_SP,
                specifiers: vec![swc::ImportSpecifier::Namespace(
                    swc_ecma_ast::ImportStarAsSpecifier {
                        span: DUMMY_SP,
                        local: ident_from_str("$"),
                    },
                )],
                src: Box::new(swc::Str {
                    span: DUMMY_SP,
                    value: "$internals".into(),
                    raw: None,
                }),
                type_only: false,
                with: None,
                phase: swc::ImportPhase::Source,
            }));

        let mut body: Vec<swc::ModuleItem> = Vec::new();
        body.push(internals_import);
        body.extend(items);

        swc::Module {
            span: DUMMY_SP,
            body,
            shebang: None,
        }
    }

    pub(super) fn symbol_name<I>(&self, id: I) -> &str
    where
        I: Into<SymbolId>,
    {
        self.symbols.get_symbol(id.into()).name()
    }

    pub(super) fn symbol_type_id<I>(&self, id: I) -> types::TypeId
    where
        I: Into<SymbolId>,
    {
        self.symbols.get_symbol(id.into()).ty()
    }

    pub(crate) fn with_break_target<F, T>(
        &mut self,
        target: swc::Ident,
        target_type: types::TypeId,
        callback: F,
    ) -> T
    where
        F: FnOnce(&mut Self) -> T,
    {
        let mem = self.break_target.clone();
        self.break_target = Some((target, target_type));
        let ret = callback(self);
        self.break_target = mem;
        ret
    }

    pub(crate) fn get_temp_id(&mut self) -> swc::Ident {
        let ident = ident_from_str(&format!("$_{}", self.next_temp_id));
        self.next_temp_id += 1;
        ident
    }

    pub(crate) fn resolve(&self, ty: types::TypeId) -> &types::Type {
        self.types.get(ty)
    }

    pub(crate) fn is_from_std(&self, symbol: SymbolId) -> bool {
        let symbol = self.symbols.get_symbol(symbol);
        symbol.defined_at().module() == 0
    }

    pub(crate) fn identifier_ownership(&self, id: &ir::Identifier) -> OwnershipAction {
        self.ownership.action_for(id.loc, OwnershipAction::Clone)
    }
    pub(crate) fn call_ownership(&self, call: &ir::CallExpression) -> OwnershipAction {
        self.ownership.action_for(call.loc, OwnershipAction::Move)
    }
    pub(crate) fn method_ownership(&self, call: &ir::MethodExpression) -> OwnershipAction {
        self.ownership.action_for(call.loc, OwnershipAction::Move)
    }
}
