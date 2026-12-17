use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Ident;
use syn::parse::{Parse, ParseStream};

pub(crate) struct EntityInput {
    table: syn::LitStr,
    struct_name: Option<Ident>,
    block: Option<TokenStream2>,
}

impl Parse for EntityInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let table: syn::LitStr = input
            .parse()
            .map_err(|_| input.error("expected table name string"))?;
        let struct_name = if input.peek(syn::Token![as]) {
            input.parse::<syn::Token![as]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        let block = if input.peek(syn::token::Brace) {
            let content;
            syn::braced!(content in input);
            let tokens: TokenStream2 = content.parse()?;
            Some(tokens)
        } else {
            None
        };
        if !input.is_empty() {
            return Err(input.error("unexpected tokens after entity! input"));
        }
        Ok(Self {
            table,
            struct_name,
            block,
        })
    }
}

impl EntityInput {
    pub(crate) fn expand(self) -> syn::Result<TokenStream2> {
        let table = self.table;
        let struct_name = match self.struct_name {
            Some(ident) => quote!(as #ident),
            None => TokenStream2::new(),
        };
        let block = match self.block {
            Some(tokens) => {
                let augmented = augment_derives(tokens)?;
                quote!({ #augmented })
            }
            None => quote!({ derives(Debug, Clone, ::wormx_juniper::JuniperEntity) }),
        };
        Ok(quote! {
            ::wormx::table! {
                #table #struct_name #block
            }
        })
    }
}

fn augment_derives(tokens: TokenStream2) -> syn::Result<TokenStream2> {
    let parser = |input: ParseStream<'_>| -> syn::Result<TokenStream2> {
        let mut out = TokenStream2::new();
        let mut found = false;
        while !input.is_empty() {
            if input.peek(Ident) {
                let ident: Ident = input.fork().parse()?;
                if ident == "derives" && input.peek2(syn::token::Paren) {
                    let _: Ident = input.parse()?;
                    let content;
                    syn::parenthesized!(content in input);
                    let existing: TokenStream2 = content.parse()?;
                    found = true;
                    if existing.is_empty() {
                        out.extend(quote!(derives(::wormx_juniper::JuniperEntity)));
                    } else {
                        out.extend(quote!(derives(#existing, ::wormx_juniper::JuniperEntity)));
                    }
                    if input.peek(syn::Token![,]) {
                        let comma: syn::Token![,] = input.parse()?;
                        out.extend(quote!(#comma));
                    }
                    continue;
                }
            }
            let tt: proc_macro2::TokenTree = input.parse()?;
            out.extend(std::iter::once(tt));
        }
        if !found {
            let mut prefixed = quote!(derives(Debug, Clone, ::wormx_juniper::JuniperEntity),);
            prefixed.extend(out);
            Ok(prefixed)
        } else {
            Ok(out)
        }
    };
    syn::parse::Parser::parse2(parser, tokens)
}
