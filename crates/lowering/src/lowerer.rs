use tine_checker::substitutions::Substitutions;
use tine_common::locations::Locatable;
use tine_ir::*;
use tine_symbols::table::{SymbolIndex, SymbolTable};
use tine_types::{
    store::TypeStore,
    types::{Type, TypeId},
};

pub struct LoweringResult {
    pub program: Program,
    pub types: TypeStore,
    pub symbols: SymbolTable,
}

pub struct Lowerer {
    types: TypeStore,
    symbols: SymbolTable,
    next_id: usize,
}

impl Lowerer {
    pub fn new(types: TypeStore, symbols: SymbolTable) -> Self {
        Self {
            types,
            symbols,
            next_id: 0,
        }
    }

    pub fn lower_program(mut self, program: Program) -> LoweringResult {
        let statements = program
            .statements
            .into_iter()
            .flat_map(|s| self.lower_statement(s))
            .collect();
        let program = Program { statements };
        LoweringResult {
            program,
            types: self.types,
            symbols: self.symbols,
        }
    }

    pub fn generate_id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id - 1
    }

    pub fn types(&mut self) -> &mut TypeStore {
        &mut self.types
    }

    pub fn add_type<T>(&mut self, type_: T) -> TypeId
    where
        T: Into<Type>,
    {
        self.types.add(type_)
    }

    pub fn get_type(&self, id: TypeId) -> Type {
        self.types.get(id).clone()
    }

    pub fn get_substitutions(&self, concrete: TypeId) -> (TypeId, Substitutions) {
        let (host, generic_args) = match self.get_type(concrete) {
            Type::Ref(r) => (r.inner, r.args),
            _ => (concrete, vec![]),
        };
        let host_ty = self.get_type(host);
        let type_params = host_ty.as_params().unwrap_or(&[]);
        let sub = Substitutions::with_initial(type_params, &generic_args);
        (host, sub)
    }

    pub fn add_symbol<S>(&mut self, symbol: S::SymbolKind) -> S
    where
        S: SymbolIndex,
    {
        self.symbols.insert::<S>(symbol)
    }

    pub fn get_symbol<S>(&mut self, id: S) -> &S::SymbolKind
    where
        S: SymbolIndex,
    {
        self.symbols.get(id)
    }

    /// Iterates through all the symbols captured by this expression
    pub fn dependencies<'s>(
        &'s self,
        expr: &'s Expression,
    ) -> Box<dyn Iterator<Item = &'s Identifier> + 's> {
        Box::new(
            expr.walk()
                .filter_map(|child| child.as_expression())
                .filter_map(|child| child.as_identifier())
                .filter(|i| {
                    let symbol = self.symbols.get_symbol(i.symbol);
                    !symbol.defined_at().is_within(expr.loc())
                }),
        )
    }
}
