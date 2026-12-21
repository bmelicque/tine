use crate::codegen::{
    utils::{member, safe_ident_from_str},
    CodeGenerator,
};
use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_common::locations::Location;
use tine_ir as ir;
use tine_symbols::symbols::*;
use tine_types::types;

impl CodeGenerator<'_, '_> {
    pub fn handle_function_definition(&mut self, node: ir::FunctionDefinition) -> swc::Stmt {
        match node.name.1 {
            ir::FunctionName::Function(f) => self.handle_regular_function(node, f).into(),
            ir::FunctionName::StaticMethod(m) => self.handle_static_method(node, m),
        }
    }

    pub fn handle_regular_function(
        &mut self,
        node: ir::FunctionDefinition,
        name: FunctionSymbolId,
    ) -> swc::FnDecl {
        let name = &self.symbols.get(name).name;
        let type_params = self.get_all_type_params(node.name.1.into());

        swc::FnDecl {
            ident: safe_ident_from_str(name),
            declare: false,
            function: Box::new(self.handle_function(type_params, node.params, node.body)),
        }
    }

    pub fn handle_static_method(
        &mut self,
        node: ir::FunctionDefinition,
        name: MethodSymbolId,
    ) -> swc::Stmt {
        let method = self.symbols.get(name);
        let constructor = self.generate_constructor_name(method.owner.into(), &method.owner_args);

        let type_params = self.get_all_type_params(name.into());
        let name = self.symbol_name(name);

        let left =
            swc::AssignTarget::Simple(swc::SimpleAssignTarget::Member(member(constructor, name)));

        let right = Box::new(swc::Expr::Fn(swc::FnExpr {
            ident: None,
            function: Box::new(self.handle_function(type_params, node.params, node.body)),
        }));

        swc::Stmt::Expr(swc::ExprStmt {
            span: DUMMY_SP,
            expr: Box::new(swc::Expr::Assign(swc::AssignExpr {
                left,
                right,
                ..Default::default()
            })),
        })
    }

    pub fn handle_function(
        &mut self,
        type_params: Vec<types::TypeParam>,
        params: Vec<(Location, VariableSymbolId)>,
        body: ir::Block,
    ) -> swc::Function {
        let params = self
            .handle_function_params(type_params, params)
            .into_iter()
            .map(Into::into)
            .collect();

        swc::Function {
            params,
            body: Some(self.handle_block_stmt(body)),
            ..Default::default()
        }
    }

    pub fn handle_method_definition(&mut self, node: ir::MethodDefinition) -> swc::Stmt {
        let method = self.symbols.get(node.name.1);
        let constructor = self.generate_constructor_name(method.owner.into(), &method.owner_args);
        let left = match self.is_static(&node) {
            true => member(constructor, &method.name).into(),
            false => member(member(constructor, "prototype"), &method.name).into(),
        };
        let type_params = self.get_all_type_params(node.name.1.into());
        let right = self
            .handle_function(type_params, node.params, node.body)
            .into();

        swc::Stmt::Expr(swc::ExprStmt {
            span: DUMMY_SP,
            expr: Box::new(swc::Expr::Assign(swc::AssignExpr {
                left,
                right,
                ..Default::default()
            })),
        })
    }

    pub fn get_type_params(&mut self, ty: types::TypeId) -> Vec<types::TypeParam> {
        self.resolve(ty)
            .as_function()
            .expect("expected a function")
            .type_params
            .clone()
    }

    pub fn handle_function_params(
        &mut self,
        all_type_params: Vec<types::TypeParam>,
        params: Vec<(Location, VariableSymbolId)>,
    ) -> Vec<swc::Pat> {
        let type_params = all_type_params
            .into_iter()
            .filter(|tp| tp.constraints.as_ref().map_or(0, |c| c.len()) > 0)
            .map(|tp| safe_ident_from_str(&tp.name).into())
            .collect::<Vec<_>>();
        let params = params
            .into_iter()
            .map(|p| safe_ident_from_str(&self.symbols.get(p.1).name).into())
            .collect::<Vec<_>>();
        vec![type_params, params].concat()
    }

    fn is_static(&mut self, def: &ir::MethodDefinition) -> bool {
        self.symbols.get(def.name.1).is_static()
    }

    /// Get all the type params (both the symbol's and its host's) of the given
    /// symbol's type
    fn get_all_type_params(&self, symbol: SymbolId) -> Vec<types::TypeParam> {
        let own_params = self
            .resolve(self.symbol_type_id(symbol))
            .as_params()
            .unwrap_or(&[]);

        let mut host_params = self.get_host_params(symbol);

        host_params.extend(own_params.into_iter().cloned());
        host_params
    }

    /// Get the symbol's host params
    fn get_host_params(&self, symbol: SymbolId) -> Vec<types::TypeParam> {
        let SymbolId::Method(symbol) = symbol else {
            return vec![];
        };

        let symbol = self.symbols.get(symbol);
        let owner_params = self
            .resolve(self.symbol_type_id(symbol.owner))
            .as_params()
            .unwrap_or(&[]);
        let owner_args = &symbol.owner_args;

        let mut result = Vec::new();
        use types::Type::*;
        for param in owner_params {
            let arg = owner_args.get(param).map(|&a| self.resolve(a));
            match arg {
                Some(Param(p)) => result.push(merge_params(p, param)),
                Some(_) => {}
                None => result.push(param.clone()),
            }
        }
        result
    }
}

fn merge_params(target: &types::TypeParam, extra: &types::TypeParam) -> types::TypeParam {
    let mut result = target.clone();
    if let Some(constraints) = &extra.constraints {
        result
            .constraints
            .get_or_insert_default()
            .extend(constraints);
    }
    result
}
