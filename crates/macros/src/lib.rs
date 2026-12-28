//! The macros of the `landaulet` crate, which documents them.

mod text;

use landaulet_core::Declaration;
use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Expr, ExprPath, Ident, ImplItemFn, parse_macro_input};

use text::Arguments;

/// Declares what a function costs. See the `landaulet` crate.
#[proc_macro_attribute]
pub fn cost(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let arguments = proc_macro2::TokenStream::from(arguments);
    // Reads as a free function as well as a method.
    let function = parse_macro_input!(item as ImplItemFn);
    let own = &function.sig.ident;
    let Arguments { cost, name } = Arguments::read(arguments.clone());
    let name = name.unwrap_or_else(|| own.to_string());
    let constants = Declaration::constants(&name, &cost)
        .map_err(|error| syn::Error::new_spanned(&arguments, error))
        .and_then(|constants| {
            let path = |name: String| Ok((syn::parse_str::<Expr>(&name)?, name));
            constants
                .into_iter()
                .map(path)
                .collect::<Result<Vec<_>, _>>()
        });
    let constants = match constants {
        Ok(constants) => constants,
        Err(error) => {
            let error = error.into_compile_error();
            return quote!(#error #function).into();
        }
    };
    let (values, names): (Vec<_>, Vec<_>) = constants.into_iter().unzip();
    let (constant, visible) = (constant(own), &function.vis);
    let code = quote!(#function).to_string();
    quote! {
        #function
        #[doc(hidden)]
        #visible const #constant: ::landaulet::Declared =
            ::landaulet::Declared::new(#name, #cost)
                .with(&[#((#names, || ::landaulet::Constant::value(#values))),*])
                .written(#code);
    }
    .into()
}

/// The cost that a function declares. See the `landaulet` crate.
#[proc_macro]
pub fn of(path: TokenStream) -> TokenStream {
    let mut path = parse_macro_input!(path as ExprPath);
    if let Some(last) = path.path.segments.last_mut() {
        last.ident = constant(&last.ident);
    }
    quote!(#path).into()
}

/// Where the declaration of the function `name` is kept.
fn constant(name: &Ident) -> Ident {
    let name_only = name.to_string().trim_start_matches("r#").to_uppercase();
    // A leading underscore: a declaration that nobody measures is no dead code.
    format_ident!("_COST_OF_{}", name_only, span = name.span())
}
