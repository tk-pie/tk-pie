use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};

use eg_font_converter::{FontConverter, Mapping};
use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, quote};
use rust_format::{Formatter, RustFmt};
use xbm_converter::XbmConverter;

const RAW_FONT_DIR: &str = "./resources/fonts/bdf";
const FONT_OUTPUT_DIR: &str = "./src/niceview/typography/generated/";
const RAW_IMAGE_DIR: &str = "./resources/bitmap";
const IMAGE_OUTPUT_DIR: &str = "./src/niceview/images/generated/";
const MOD_FILE_NAME: &str = "mod.rs";

/// (file_name, output_name)
const FONTS: &[(&str, &str)] = &[
    ("Tamzen10x20r", "tamzen_10x20r"),
    ("Tamzen10x20b", "tamzen_10x20b"),
    ("5x7", "small_5x7"),
];

/// (input, output)
const XBMS: &[(&str, &str)] = &[
    ("battery_full", "battery_full"),
    ("battery_three_quarter", "battery_three_quarter"),
    ("battery_half", "battery_half"),
    ("battery_quarter", "battery_quarter"),
    ("bluetooth", "bluetooth_connected"),
    ("no_bluetooth", "bluetooth_disconnected"),
    ("pie", "pie"),
    ("usb", "usb"),
    ("no_usb", "no_usb"),
];

/// Parse, compile and re-store fonts.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=TK_PIE_LOG");

    check_log_filter();

    load_fonts();

    load_xbms();
}

fn check_log_filter() {
    let Ok(spec) = std::env::var("TK_PIE_LOG") else {
        return;
    };

    if spec.contains('/') {
        panic!("Error parsing `TK_PIE_LOG`: message filters ('/') are not supported");
    }

    if let Err(e) = env_filter::Builder::new().try_parse(&spec) {
        panic!("Error parsing `TK_PIE_LOG`: {e}");
    }
}

fn load_fonts() {
    let mut mod_file =
        File::create(format!("{FONT_OUTPUT_DIR}/mod.rs")).expect("Open fonts mod.rs");
    for (file_name, output_name) in FONTS {
        load_font(file_name, output_name);
        writeln!(&mut mod_file, "pub mod {output_name};").expect("Write to fonts mod.rs");
    }
}

fn load_font<'a>(file_name: &'a str, output_name: &'a str) {
    let font = FontConverter::with_file(format!("{RAW_FONT_DIR}/{file_name}.bdf"), output_name)
        .glyphs(Mapping::Iso8859_1)
        .missing_glyph_substitute(' ')
        .convert_eg_bdf()
        .expect("Failed to convert large font");

    font.save(FONT_OUTPUT_DIR).expect("Failed to save font");
}

fn load_xbms() {
    for (input, output) in XBMS {
        load_xbm(input, output);
    }
    generate_images_mod_file();
}

fn load_xbm(input: &str, output: &str) {
    let input_path = Path::new(RAW_IMAGE_DIR).join(input).with_extension("xbm");
    XbmConverter::from_file(input_path, output)
        .convert_xbm()
        .expect("Failed to convert xbm file")
        .save(IMAGE_OUTPUT_DIR)
        .expect("Failed to save converted xbm output");
}

// Generates a `mod.rs` file in the `IMAGE_OUTPUT_DIR`,
// adding all the other .rs files in that dir to the repo (via mod statements)
// and creates an enum, `Icon`, with an arm for each image among those Rust files.
fn generate_images_mod_file() {
    let mut file_names = fs::read_dir(IMAGE_OUTPUT_DIR)
        .expect("Failed to read image dir")
        .filter_map(|entry| {
            let entry = entry.expect("Failed to read file entry");
            let path = entry.path();

            if !path.is_file() {
                return None;
            }

            let name = path
                .file_name()
                .expect("Failed to read file name")
                .to_string_lossy()
                .to_string();

            if name == MOD_FILE_NAME {
                return None;
            }

            name.strip_suffix(".rs").map(|n| n.to_string())
        })
        .collect::<Vec<_>>();
    // Ensure consistent ordering of mod.rs content.
    file_names.sort();

    let mods = file_names
        .iter()
        .map(|name| {
            let name = Ident::new(name, Span::call_site());
            quote! {
                mod #name;
            }
        })
        .collect::<TokenStream>();

    let enum_variant_names = file_names
        .iter()
        .map(|name| {
            (
                name,
                name.split("_")
                    .map(|part| {
                        part.to_lowercase()
                            .chars()
                            .enumerate()
                            .map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c })
                            .collect::<String>()
                    })
                    .collect::<String>(),
            )
        })
        .map(|(name, enum_name)| {
            (
                Ident::new(name, Span::call_site()).to_token_stream(),
                Ident::new(&enum_name, Span::call_site()).to_token_stream(),
            )
        })
        .collect::<Vec<_>>();

    let enum_variant_decls = enum_variant_names
        .iter()
        .map(|(_, enum_name)| enum_name)
        .map(|name| quote! { #name, })
        .collect::<TokenStream>();

    let enum_match_arms = enum_variant_names
        .iter()
        .map(|(name, enum_name)| {
            quote! { Icon::#enum_name => #name::IMAGE_DATA.iter(), }
        })
        .collect::<TokenStream>();

    let all_variants = enum_variant_names
        .iter()
        .map(|(_, enum_name)| quote! { Icon::#enum_name, })
        .collect::<TokenStream>();

    let enum_content = quote! {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, ::msgpck::MsgPack, ::msgpck::MsgUnpack)]
        pub enum Icon {
            #enum_variant_decls
        }

        impl Icon {
            /// Every icon, in declaration order.
            pub const ALL: &[Icon] = &[#all_variants];

            #[allow(missing_docs)]
            pub fn get_image<'a>(&self) -> xbm_image::Iter<'a> {
                match &self {
                    #enum_match_arms
                }
            }
        }
    };

    let content = quote! {
        #mods

        #enum_content
    };

    let prettyfied = RustFmt::new()
        .format_str(content.to_string())
        .expect("Failed to format mod output");

    let mut file = fs::File::create(format!("{IMAGE_OUTPUT_DIR}{MOD_FILE_NAME}"))
        .expect("Failed to open/create mod.rs file");

    file.write_all(prettyfied.as_bytes())
        .expect("Failed to read mod.rs file content");
}
