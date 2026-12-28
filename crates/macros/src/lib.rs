//! The macros of the `landaulet` crate, which documents them.

use landaulet_core::Declaration;
use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{ExprPath, Ident, ImplItemFn, LitStr, Token, parse_macro_input};

/// Declares what a function costs. See the `landaulet` crate.
#[proc_macro_attribute]
pub fn cost(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let arguments = parse_macro_input!(arguments as Arguments);
    // Reads as a free function as well as a method.
    let function = parse_macro_input!(item as ImplItemFn);
    let name = &function.sig.ident;
    let shown = arguments
        .name
        .as_ref()
        .map_or_else(|| name.to_string(), LitStr::value);
    let text = |formula: &Option<LitStr>| formula.as_ref().map(LitStr::value);
    let (worst, amortized) = (&arguments.worst, &arguments.amortized);
    let read = Declaration::new(
        &shown,
        &arguments.average.value(),
        text(worst).as_deref(),
        text(amortized).as_deref(),
    );
    if let Err(error) = read {
        let error = syn::Error::new_spanned(&arguments.average, error).into_compile_error();
        return quote!(#error #function).into();
    }
    let constant = constant(name);
    let visible = &function.vis;
    let average = &arguments.average;
    let (worst, amortized) = (option(worst.as_ref()), option(amortized.as_ref()));
    quote! {
        #function
        #[doc(hidden)]
        #visible const #constant: ::landaulet::Declared =
            ::landaulet::Declared::new(#shown, #average, #worst, #amortized);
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

fn option(text: Option<&LitStr>) -> proc_macro2::TokenStream {
    text.map_or_else(
        || quote!(::core::option::Option::None),
        |text| quote!(::core::option::Option::Some(#text)),
    )
}

/// `average = "...", worst = "...", amortized = "...", name = "..."`, all but the first optional.
struct Arguments {
    average: LitStr,
    worst: Option<LitStr>,
    amortized: Option<LitStr>,
    name: Option<LitStr>,
}

impl Parse for Arguments {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let (mut average, mut worst, mut amortized, mut name) = (None, None, None, None);
        let start = input.span();
        for argument in Punctuated::<Argument, Token![,]>::parse_terminated(input)? {
            let field = match argument.key.to_string().as_str() {
                "average" => &mut average,
                "worst" => &mut worst,
                "amortized" => &mut amortized,
                "name" => &mut name,
                _ => {
                    let expected = "expected `average`, `worst`, `amortized` or `name`";
                    return Err(syn::Error::new(argument.key.span(), expected));
                }
            };
            if field.replace(argument.value).is_some() {
                return Err(syn::Error::new(argument.key.span(), "given twice"));
            }
        }
        Ok(Self {
            average: average
                .ok_or_else(|| syn::Error::new(start, "expected `average = \"...\"`"))?,
            worst,
            amortized,
            name,
        })
    }
}

struct Argument {
    key: Ident,
    value: LitStr,
}

impl Parse for Argument {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let key = input.parse()?;
        input.parse::<Token![=]>()?;
        Ok(Self {
            key,
            value: input.parse()?,
        })
    }
}
