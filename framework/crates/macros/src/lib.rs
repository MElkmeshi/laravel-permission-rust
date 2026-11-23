use proc_macro::TokenStream;
use quote::quote;
use syn::{
    Attribute, Expr, ImplItem, ItemImpl, Lit, Token, parse_macro_input, punctuated::Punctuated,
};

/// Register class and method authorization metadata through `HasMiddleware`.
#[proc_macro_attribute]
pub fn controller(_arguments: TokenStream, input: TokenStream) -> TokenStream {
    let mut implementation = parse_macro_input!(input as ItemImpl);
    let mut checks = Vec::new();
    let result = (|| -> syn::Result<()> {
        extract(&mut implementation.attrs, None, &mut checks)?;
        for item in &mut implementation.items {
            if let ImplItem::Fn(method) = item {
                extract(
                    &mut method.attrs,
                    Some(method.sig.ident.to_string()),
                    &mut checks,
                )?;
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        return error.into_compile_error().into();
    }
    let (generics, _, clause) = implementation.generics.split_for_impl();
    let model = &implementation.self_ty;
    quote! {
        #implementation
        impl #generics ::spatie_laravel_contracts::routing::HasMiddleware for #model #clause {
            fn middleware() -> Vec<::spatie_laravel_contracts::routing::ControllerMiddleware> { vec![#(#checks),*] }
        }
    }.into()
}

fn extract(
    attributes: &mut Vec<Attribute>,
    action: Option<String>,
    checks: &mut Vec<proc_macro2::TokenStream>,
) -> syn::Result<()> {
    let mut retained = Vec::new();
    for attribute in attributes.drain(..) {
        let authorize = attribute.path().is_ident("authorize");
        if !authorize && !attribute.path().is_ident("middleware") {
            retained.push(attribute);
            continue;
        }
        let arguments =
            attribute.parse_args_with(Punctuated::<Expr, Token![,]>::parse_terminated)?;
        let Some(Expr::Lit(name)) = arguments.first() else {
            return Err(syn::Error::new_spanned(
                attribute,
                "expected a middleware or ability string",
            ));
        };
        let Lit::Str(name) = &name.lit else {
            return Err(syn::Error::new_spanned(name, "expected a string"));
        };
        let name = if authorize {
            format!("can:{}", name.value())
        } else {
            name.value()
        };
        let mut check =
            quote! { ::spatie_laravel_contracts::routing::ControllerMiddleware::new(#name) };
        if let Some(action) = &action {
            check = quote! { #check.only(&[#action]) };
        }
        for argument in arguments.iter().skip(1) {
            let Expr::Call(call) = argument else {
                return Err(syn::Error::new_spanned(
                    argument,
                    "expected only(...) or except(...)",
                ));
            };
            let Expr::Path(path) = call.func.as_ref() else {
                return Err(syn::Error::new_spanned(argument, "expected only or except"));
            };
            let actions = &call.args;
            if path.path.is_ident("only") {
                check = quote! { #check.only(&[#actions]) };
            } else if path.path.is_ident("except") {
                check = quote! { #check.except(&[#actions]) };
            } else {
                return Err(syn::Error::new_spanned(path, "expected only or except"));
            }
        }
        checks.push(check);
    }
    *attributes = retained;
    Ok(())
}
