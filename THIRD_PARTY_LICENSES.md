# Third-party licenses

Generated inventory of third-party components shipped with or linked into Pinboard.
This file is informational and **not legal advice**. Regenerate before each release
(`cargo license --json`, `npx license-checker --production --json`; see docs/legal-audit.md).

Pinboard's own code: `core/` MIT OR Apache-2.0; `engine/`, `desktop/`, `discovery/` GPL-3.0-only
(see LICENSE, LICENSE-MIT, LICENSE-APACHE). Board art is CC BY-SA 4.0 (see NOTICE-art.md).

## Fonts and logo glyphs

- **Inter** (via `@fontsource-variable/inter`), SIL Open Font License 1.1, (c) The Inter Project Authors
  (https://github.com/rsms/inter). Bundled as woff2 files inside the app. The OFL text is reproduced below.
  The font may be bundled with software but not sold on its own.
- **JetBrains Mono Bold**, SIL OFL 1.1, (c) 2020 The JetBrains Mono Project Authors. Only outlined glyph
  paths in the logo SVGs; full text in `assets/logo/OFL-JetBrainsMono.txt`.
- **Lucide icons** (`@lucide/svelte`), ISC (plus MIT for portions derived from Feather).

## Rust crates (desktop app dependency graph, all platforms)

Distinct licenses: 
(Apache-2.0 OR MIT) AND Unicode-3.0, 0BSD OR Apache-2.0 OR MIT, Apache-2.0, Apache-2.0 AND MIT, Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT, Apache-2.0 OR BSD-3-Clause OR MIT, Apache-2.0 OR CC0-1.0 OR MIT-0, Apache-2.0 OR LGPL-2.1-or-later OR MIT, Apache-2.0 OR MIT, Apache-2.0 OR MIT OR Zlib, Apache-2.0 WITH LLVM-exception, BSD-3-Clause, BSD-3-Clause AND MIT, BSD-3-Clause OR MIT, GPL-3.0, ISC, MIT, MIT OR Unlicense, MPL-2.0, Unicode-3.0, Zlib

Obligations in short: MIT/BSD/ISC/Zlib/Apache-2.0 require keeping copyright and license notices (Apache-2.0 also NOTICE files, if any); MPL-2.0 (cssparser, selectors and friends) requires offering the source of those files (unmodified upstream source satisfies this); `OR` expressions let us choose the permissive option.

| Crate | Version | License | Repository |
|---|---|---|---|
| adler2 | 2.0.1 | 0BSD OR Apache-2.0 OR MIT | https://github.com/oyvindln/adler2 |
| aho-corasick | 1.1.5 | MIT OR Unlicense | https://github.com/BurntSushi/aho-corasick |
| alloc-no-stdlib | 3.0.0 | BSD-3-Clause | https://github.com/dropbox/rust-alloc-no-stdlib |
| alloc-stdlib | 0.3.0 | BSD-3-Clause | https://github.com/dropbox/rust-alloc-no-stdlib |
| android_system_properties | 0.1.6 | Apache-2.0 OR MIT | https://github.com/nical/android_system_properties |
| anyhow | 1.0.105 | Apache-2.0 OR MIT | https://github.com/dtolnay/anyhow |
| atk | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| atk-sys | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | https://github.com/smol-rs/atomic-waker |
| autocfg | 1.5.1 | Apache-2.0 OR MIT | https://github.com/cuviper/autocfg |
| base64 | 0.21.7 | Apache-2.0 OR MIT | https://github.com/marshallpierce/rust-base64 |
| base64 | 0.23.1 | Apache-2.0 OR MIT | https://github.com/marshallpierce/rust-base64 |
| bit-set | 0.8.0 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-set |
| bit-set | 0.11.1 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| bit-vec | 0.8.0 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| bit-vec | 0.10.2 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| bitflags | 1.3.2 | Apache-2.0 OR MIT | https://github.com/bitflags/bitflags |
| bitflags | 2.13.2 | Apache-2.0 OR MIT | https://github.com/bitflags/bitflags |
| block-buffer | 0.10.4 | Apache-2.0 OR MIT | https://github.com/RustCrypto/utils |
| block-buffer | 0.12.1 | Apache-2.0 OR MIT | https://github.com/RustCrypto/utils |
| block2 | 0.6.2 | MIT | https://github.com/madsmtm/objc2 |
| brotli | 9.1.3 | BSD-3-Clause AND MIT | https://github.com/dropbox/rust-brotli |
| brotli-decompressor | 6.3.2 | BSD-3-Clause OR MIT | https://github.com/dropbox/rust-brotli-decompressor |
| bs58 | 0.5.1 | Apache-2.0 OR MIT | https://github.com/Nullus157/bs58-rs |
| bumpalo | 3.20.4 | Apache-2.0 OR MIT | https://github.com/fitzgen/bumpalo |
| bytemuck | 1.25.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/Lokathor/bytemuck |
| byteorder | 1.5.0 | MIT OR Unlicense | https://github.com/BurntSushi/byteorder |
| bytes | 1.12.2 | MIT | https://github.com/tokio-rs/bytes |
| cairo-rs | 0.18.5 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| cairo-sys-rs | 0.18.2 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| camino | 1.2.6 | Apache-2.0 OR MIT | https://github.com/camino-rs/camino |
| cargo-platform | 0.1.9 | Apache-2.0 OR MIT | https://github.com/rust-lang/cargo |
| cargo_metadata | 0.19.2 | MIT | https://github.com/oli-obk/cargo_metadata |
| cargo_toml | 1.0.1 | Apache-2.0 OR MIT | https://gitlab.com/lib.rs/cargo_toml |
| cc | 1.11.3 | Apache-2.0 OR MIT | https://github.com/rust-lang/cc-rs |
| cesu8 | 1.1.0 | Apache-2.0 OR MIT | https://github.com/emk/cesu8-rs |
| cfb | 0.14.0 | MIT | https://github.com/mdsteele/rust-cfb |
| cfg-expr | 0.15.8 | Apache-2.0 OR MIT | https://github.com/EmbarkStudios/cfg-expr |
| cfg-if | 1.0.5 | Apache-2.0 OR MIT | https://github.com/rust-lang/cfg-if |
| chrono | 0.4.45 | Apache-2.0 OR MIT | https://github.com/chronotope/chrono |
| combine | 4.6.9 | MIT | https://github.com/Marwes/combine |
| const-oid | 0.10.3 | Apache-2.0 OR MIT | https://github.com/RustCrypto/formats |
| cookie | 0.18.3 | Apache-2.0 OR MIT | https://github.com/SergioBenitez/cookie-rs |
| core-foundation | 0.10.1 | Apache-2.0 OR MIT | https://github.com/servo/core-foundation-rs |
| core-foundation-sys | 0.8.7 | Apache-2.0 OR MIT | https://github.com/servo/core-foundation-rs |
| core-graphics | 0.25.0 | Apache-2.0 OR MIT | https://github.com/servo/core-foundation-rs |
| core-graphics-types | 0.2.0 | Apache-2.0 OR MIT | https://github.com/servo/core-foundation-rs |
| cpufeatures | 0.2.17 | Apache-2.0 OR MIT | https://github.com/RustCrypto/utils |
| cpufeatures | 0.3.1 | Apache-2.0 OR MIT | https://github.com/RustCrypto/utils |
| crc32fast | 1.5.5 | Apache-2.0 OR MIT | https://github.com/srijs/rust-crc32fast |
| crossbeam-channel | 0.5.17 | Apache-2.0 OR MIT | https://github.com/crossbeam-rs/crossbeam |
| crossbeam-utils | 0.8.23 | Apache-2.0 OR MIT | https://github.com/crossbeam-rs/crossbeam |
| crypto-common | 0.1.7 | Apache-2.0 OR MIT | https://github.com/RustCrypto/traits |
| crypto-common | 0.2.2 | Apache-2.0 OR MIT | https://github.com/RustCrypto/traits |
| cssparser | 0.37.0 | MPL-2.0 | https://github.com/servo/rust-cssparser |
| cssparser | 0.38.0 | MPL-2.0 | https://github.com/servo/rust-cssparser |
| cssparser-macros | 0.7.1 | MPL-2.0 | https://github.com/servo/rust-cssparser |
| ctor | 1.0.14 | Apache-2.0 OR MIT | https://github.com/mmastrac/linktime |
| darling | 0.24.1 | MIT | https://github.com/TedDriggs/darling |
| darling_core | 0.24.1 | MIT | https://github.com/TedDriggs/darling |
| darling_macro | 0.24.1 | MIT | https://github.com/TedDriggs/darling |
| dbus | 0.9.12 | Apache-2.0 OR MIT | https://github.com/diwic/dbus-rs |
| deranged | 0.5.9 | Apache-2.0 OR MIT | https://github.com/jhpratt/deranged |
| derive_more | 2.1.1 | MIT | https://github.com/JelteF/derive_more |
| derive_more-impl | 2.1.1 | MIT | https://github.com/JelteF/derive_more |
| digest | 0.10.7 | Apache-2.0 OR MIT | https://github.com/RustCrypto/traits |
| digest | 0.11.3 | Apache-2.0 OR MIT | https://github.com/RustCrypto/traits |
| dirs | 7.0.0 | Apache-2.0 OR MIT | https://codeberg.org/dirs/dirs-rs |
| dirs-sys | 0.5.0 | Apache-2.0 OR MIT | https://github.com/dirs-dev/dirs-sys-rs |
| dispatch2 | 0.3.1 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| displaydoc | 0.2.7 | Apache-2.0 OR MIT | https://github.com/yaahc/displaydoc |
| dlopen2 | 0.8.2 | MIT | https://github.com/OpenByteDev/dlopen2 |
| dlopen2_derive | 0.4.3 | MIT | https://github.com/OpenByteDev/dlopen2 |
| dom_query | 0.28.0 | MIT | https://github.com/niklak/dom_query |
| dom_query | 0.29.0 | MIT | https://github.com/niklak/dom_query |
| dpi | 0.1.2 | Apache-2.0 AND MIT | https://github.com/rust-windowing/winit |
| dtoa | 1.0.11 | Apache-2.0 OR MIT | https://github.com/dtolnay/dtoa |
| dtoa-short | 0.3.5 | MPL-2.0 | https://github.com/upsuper/dtoa-short |
| dunce | 1.0.5 | Apache-2.0 OR CC0-1.0 OR MIT-0 | https://gitlab.com/kornelski/dunce |
| dyn-clone | 1.0.20 | Apache-2.0 OR MIT | https://github.com/dtolnay/dyn-clone |
| embed-resource | 3.0.12 | MIT | https://github.com/nabijaczleweli/rust-embed-resource |
| embed_plist | 1.2.2 | Apache-2.0 OR MIT | https://github.com/nvzqz/embed-plist-rs |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/equivalent |
| erased-serde | 0.4.11 | Apache-2.0 OR MIT | https://github.com/dtolnay/erased-serde |
| errno | 0.3.15 | Apache-2.0 OR MIT | https://github.com/lambda-fairy/rust-errno |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | https://github.com/smol-rs/fastrand |
| fdeflate | 0.3.7 | Apache-2.0 OR MIT | https://github.com/image-rs/fdeflate |
| field-offset | 0.3.6 | Apache-2.0 OR MIT | https://github.com/Diggsey/rust-field-offset |
| find-msvc-tools | 0.1.15 | Apache-2.0 OR MIT | https://github.com/rust-lang/cc-rs |
| flate2 | 1.1.11 | Apache-2.0 OR MIT | https://github.com/rust-lang/flate2-rs |
| fnv | 1.0.7 | Apache-2.0 OR MIT | https://github.com/servo/rust-fnv |
| foldhash | 0.2.0 | Zlib | https://github.com/orlp/foldhash |
| foreign-types | 0.5.0 | Apache-2.0 OR MIT | https://github.com/sfackler/foreign-types |
| foreign-types-macros | 0.2.4 | Apache-2.0 OR MIT | https://github.com/sfackler/foreign-types |
| foreign-types-shared | 0.3.1 | Apache-2.0 OR MIT | https://github.com/sfackler/foreign-types |
| form_urlencoded | 1.2.3 | Apache-2.0 OR MIT | https://github.com/servo/rust-url |
| futures-channel | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| futures-core | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| futures-executor | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| futures-io | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| futures-macro | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| futures-sink | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| futures-task | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| futures-util | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/futures-rs |
| gdk | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| gdk-pixbuf | 0.18.5 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| gdk-pixbuf-sys | 0.18.0 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| gdk-sys | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| gdkwayland-sys | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| gdkx11 | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| gdkx11-sys | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| generic-array | 0.14.7 | MIT | https://github.com/fizyk20/generic-array.git |
| getrandom | 0.3.4 | Apache-2.0 OR MIT | https://github.com/rust-random/getrandom |
| getrandom | 0.4.3 | Apache-2.0 OR MIT | https://github.com/rust-random/getrandom |
| gio | 0.18.4 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| gio-sys | 0.18.1 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| glib | 0.18.5 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| glib-macros | 0.18.5 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| glib-sys | 0.18.1 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| glob | 0.3.4 | Apache-2.0 OR MIT | https://github.com/rust-lang/glob |
| gobject-sys | 0.18.0 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| gtk | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| gtk-sys | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| gtk3-macros | 0.18.2 | MIT | https://github.com/gtk-rs/gtk3-rs |
| hashbrown | 0.12.3 | Apache-2.0 OR MIT | https://github.com/rust-lang/hashbrown |
| hashbrown | 0.17.2 | Apache-2.0 OR MIT | https://github.com/rust-lang/hashbrown |
| heck | 0.4.1 | Apache-2.0 OR MIT | https://github.com/withoutboats/heck |
| heck | 0.5.0 | Apache-2.0 OR MIT | https://github.com/withoutboats/heck |
| hex | 0.4.3 | Apache-2.0 OR MIT | https://github.com/KokaKiwi/rust-hex |
| html5ever | 0.39.0 | Apache-2.0 OR MIT | https://github.com/servo/html5ever |
| html5ever | 0.40.1 | Apache-2.0 OR MIT | https://github.com/servo/html5ever |
| http | 1.5.0 | Apache-2.0 OR MIT | https://github.com/hyperium/http |
| http-body | 1.1.0 | MIT | https://github.com/hyperium/http-body |
| http-body-util | 0.1.5 | MIT | https://github.com/hyperium/http-body |
| httparse | 1.10.1 | Apache-2.0 OR MIT | https://github.com/seanmonstar/httparse |
| hybrid-array | 0.4.15 | Apache-2.0 OR MIT | https://github.com/RustCrypto/hybrid-array |
| hyper | 1.13.0 | MIT | https://github.com/hyperium/hyper |
| hyper-util | 0.1.21 | MIT | https://github.com/hyperium/hyper-util |
| iana-time-zone | 0.1.65 | Apache-2.0 OR MIT | https://github.com/strawlab/iana-time-zone |
| iana-time-zone-haiku | 0.1.2 | Apache-2.0 OR MIT | https://github.com/strawlab/iana-time-zone |
| ico | 0.6.0 | MIT | https://github.com/mdsteele/rust-ico |
| icu_collections | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_locale_core | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_normalizer | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_properties | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_properties_data | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_provider | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| ident_case | 1.0.1 | Apache-2.0 OR MIT | https://github.com/TedDriggs/ident_case |
| idna | 1.1.0 | Apache-2.0 OR MIT | https://github.com/servo/rust-url/ |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT | https://github.com/hsivonen/idna_adapter |
| indexmap | 1.9.3 | Apache-2.0 OR MIT | https://github.com/bluss/indexmap |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/indexmap |
| infer | 0.22.0 | MIT | https://github.com/bojand/infer |
| ipnet | 2.12.2 | Apache-2.0 OR MIT | https://github.com/krisprice/ipnet |
| itoa | 1.0.19 | Apache-2.0 OR MIT | https://github.com/dtolnay/itoa |
| javascriptcore-rs | 1.1.2 | MIT | https://github.com/tauri-apps/javascriptcore-rs |
| javascriptcore-rs-sys | 1.1.1 | MIT | https://github.com/tauri-apps/javascriptcore-rs |
| jiff | 0.2.46 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff | 1.0.2 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-core | 0.1.8 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-core | 1.0.1 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-static | 0.2.46 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-static | 1.0.2 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-tzdb | 0.1.10 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-tzdb | 1.0.0 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-tzdb-platform | 0.1.3 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jiff-tzdb-platform | 1.0.0 | MIT OR Unlicense | https://github.com/BurntSushi/jiff |
| jni | 0.21.1 | Apache-2.0 OR MIT | https://github.com/jni-rs/jni-rs |
| jni-sys | 0.3.1 | Apache-2.0 OR MIT | https://github.com/jni-rs/jni-sys |
| jni-sys | 0.4.1 | Apache-2.0 OR MIT | https://github.com/jni-rs/jni-sys |
| jni-sys-macros | 0.4.1 | Apache-2.0 OR MIT | https://github.com/jni-rs/jni-sys |
| js-sys | 0.3.107 | Apache-2.0 OR MIT | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| json-patch | 4.2.0 | Apache-2.0 OR MIT | https://github.com/idubrov/json-patch |
| jsonptr | 0.7.1 | Apache-2.0 OR MIT | https://github.com/chanced/jsonptr |
| keyboard-types | 0.8.3 | Apache-2.0 OR MIT | https://github.com/rust-windowing/keyboard-types |
| libappindicator | 0.9.0 | Apache-2.0 OR MIT |  |
| libappindicator-sys | 0.9.0 | Apache-2.0 OR MIT |  |
| libc | 0.2.191 | Apache-2.0 OR MIT | https://github.com/rust-lang/libc |
| libdbus-sys | 0.2.7 | Apache-2.0 OR MIT | https://github.com/diwic/dbus-rs |
| libloading | 0.7.4 | ISC | https://github.com/nagisa/rust_libloading/ |
| libredox | 0.1.25 | MIT | https://gitlab.redox-os.org/redox-os/libredox.git |
| link-section | 0.19.4 | Apache-2.0 OR MIT | https://github.com/mmastrac/linktime |
| linux-raw-sys | 0.12.1 | Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT | https://github.com/sunfishcode/linux-raw-sys |
| litemap | 0.8.3 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| lock_api | 0.4.14 | Apache-2.0 OR MIT | https://github.com/Amanieu/parking_lot |
| log | 0.4.35 | Apache-2.0 OR MIT | https://github.com/rust-lang/log |
| markup5ever | 0.39.0 | Apache-2.0 OR MIT | https://github.com/servo/html5ever |
| markup5ever | 0.40.0 | Apache-2.0 OR MIT | https://github.com/servo/html5ever |
| memchr | 2.8.3 | MIT OR Unlicense | https://github.com/BurntSushi/memchr |
| memoffset | 0.9.1 | MIT | https://github.com/Gilnaa/memoffset |
| mime | 0.3.18 | Apache-2.0 OR MIT | https://github.com/hyperium/mime |
| miniz_oxide | 0.8.9 | Apache-2.0 OR MIT OR Zlib | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| miniz_oxide | 0.9.1 | Apache-2.0 OR MIT OR Zlib | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| mio | 1.2.5 | MIT | https://github.com/tokio-rs/mio |
| muda | 0.20.0 | Apache-2.0 OR MIT | https://github.com/tauri-apps/muda |
| ndk | 0.9.0 | Apache-2.0 OR MIT | https://github.com/rust-mobile/ndk |
| ndk-context | 0.1.1 | Apache-2.0 OR MIT | https://github.com/rust-windowing/android-ndk-rs |
| ndk-sys | 0.6.0+11769913 | Apache-2.0 OR MIT | https://github.com/rust-mobile/ndk |
| new_debug_unreachable | 1.0.6 | MIT | https://github.com/mbrubeck/rust-debug-unreachable |
| num-conv | 0.2.2 | Apache-2.0 OR MIT | https://github.com/jhpratt/num-conv |
| num-traits | 0.2.19 | Apache-2.0 OR MIT | https://github.com/rust-num/num-traits |
| num_enum | 0.7.6 | Apache-2.0 OR BSD-3-Clause OR MIT | https://github.com/illicitonion/num_enum |
| num_enum_derive | 0.7.6 | Apache-2.0 OR BSD-3-Clause OR MIT | https://github.com/illicitonion/num_enum |
| objc2 | 0.6.5 | MIT | https://github.com/madsmtm/objc2 |
| objc2-app-kit | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-cloud-kit | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-core-data | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-core-foundation | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-core-graphics | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-core-image | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-core-location | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-core-text | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-core-video | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-encode | 4.1.0 | MIT | https://github.com/madsmtm/objc2 |
| objc2-exception-helper | 0.1.1 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-foundation | 0.3.2 | MIT | https://github.com/madsmtm/objc2 |
| objc2-io-surface | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-javascript-core | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-quartz-core | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-security | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-ui-kit | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-user-notifications | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| objc2-web-kit | 0.3.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/madsmtm/objc2 |
| once_cell | 1.21.4 | Apache-2.0 OR MIT | https://github.com/matklad/once_cell |
| option-ext | 0.2.0 | MPL-2.0 | https://github.com/soc/option-ext.git |
| pango | 0.18.3 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| pango-sys | 0.18.0 | MIT | https://github.com/gtk-rs/gtk-rs-core |
| parking_lot | 0.12.5 | Apache-2.0 OR MIT | https://github.com/Amanieu/parking_lot |
| parking_lot_core | 0.9.12 | Apache-2.0 OR MIT | https://github.com/Amanieu/parking_lot |
| percent-encoding | 2.3.2 | Apache-2.0 OR MIT | https://github.com/servo/rust-url/ |
| phf | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| phf | 0.14.0 | MIT | https://github.com/rust-phf/rust-phf |
| phf_codegen | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| phf_codegen | 0.14.0 | MIT | https://github.com/rust-phf/rust-phf |
| phf_generator | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| phf_generator | 0.14.0 | MIT | https://github.com/rust-phf/rust-phf |
| phf_macros | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| phf_macros | 0.14.0 | MIT | https://github.com/rust-phf/rust-phf |
| phf_shared | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| phf_shared | 0.14.0 | MIT | https://github.com/rust-phf/rust-phf |
| pin-project-lite | 0.2.18 | Apache-2.0 OR MIT | https://github.com/taiki-e/pin-project-lite |
| pkg-config | 0.3.34 | Apache-2.0 OR MIT | https://github.com/rust-lang/pkg-config-rs |
| plist | 1.10.4 | MIT | https://github.com/ebarnard/rust-plist/ |
| png | 0.18.1 | Apache-2.0 OR MIT | https://github.com/image-rs/image-png |
| portable-atomic | 1.15.0 | Apache-2.0 OR MIT | https://github.com/taiki-e/portable-atomic |
| portable-atomic-util | 0.2.8 | Apache-2.0 OR MIT | https://github.com/taiki-e/portable-atomic-util |
| potential_utf | 0.1.6 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| powerfmt | 0.2.1 | Apache-2.0 OR MIT | https://github.com/jhpratt/powerfmt |
| precomputed-hash | 0.1.1 | MIT | https://github.com/emilio/precomputed-hash |
| proc-macro-crate | 1.3.1 | Apache-2.0 OR MIT | https://github.com/bkchr/proc-macro-crate |
| proc-macro-crate | 2.0.0 | Apache-2.0 OR MIT | https://github.com/bkchr/proc-macro-crate |
| proc-macro-crate | 3.5.0 | Apache-2.0 OR MIT | https://github.com/bkchr/proc-macro-crate |
| proc-macro-error | 1.0.4 | Apache-2.0 OR MIT | https://gitlab.com/CreepySkeleton/proc-macro-error |
| proc-macro-error-attr | 1.0.4 | Apache-2.0 OR MIT | https://gitlab.com/CreepySkeleton/proc-macro-error |
| proc-macro2 | 1.0.107 | Apache-2.0 OR MIT | https://github.com/dtolnay/proc-macro2 |
| quick-xml | 0.42.0 | MIT | https://github.com/tafia/quick-xml |
| quote | 1.0.47 | Apache-2.0 OR MIT | https://github.com/dtolnay/quote |
| r-efi | 5.3.0 | Apache-2.0 OR LGPL-2.1-or-later OR MIT | https://github.com/r-efi/r-efi |
| r-efi | 6.0.0 | Apache-2.0 OR LGPL-2.1-or-later OR MIT | https://github.com/r-efi/r-efi |
| raw-window-handle | 0.6.2 | Apache-2.0 OR MIT OR Zlib | https://github.com/rust-windowing/raw-window-handle |
| redox_syscall | 0.5.18 | MIT | https://gitlab.redox-os.org/redox-os/syscall |
| redox_users | 0.5.3 | MIT | https://gitlab.redox-os.org/redox-os/users |
| ref-cast | 1.0.27 | Apache-2.0 OR MIT | https://github.com/dtolnay/ref-cast |
| ref-cast-impl | 1.0.27 | Apache-2.0 OR MIT | https://github.com/dtolnay/ref-cast |
| regex | 1.13.2 | Apache-2.0 OR MIT | https://github.com/rust-lang/regex |
| regex-automata | 0.4.19 | Apache-2.0 OR MIT | https://github.com/rust-lang/regex |
| regex-syntax | 0.8.12 | Apache-2.0 OR MIT | https://github.com/rust-lang/regex |
| reqwest | 0.13.5 | Apache-2.0 OR MIT | https://github.com/seanmonstar/reqwest |
| rfd | 0.17.2 | MIT | https://github.com/PolyMeilex/rfd |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT | https://github.com/rust-lang/rustc-hash |
| rustc_version | 0.4.1 | Apache-2.0 OR MIT | https://github.com/djc/rustc-version-rs |
| rustix | 1.1.6 | Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT | https://github.com/bytecodealliance/rustix |
| rustversion | 1.0.23 | Apache-2.0 OR MIT | https://github.com/dtolnay/rustversion |
| same-file | 1.0.6 | MIT OR Unlicense | https://github.com/BurntSushi/same-file |
| schemars | 0.8.22 | MIT | https://github.com/GREsau/schemars |
| schemars | 0.9.0 | MIT | https://github.com/GREsau/schemars |
| schemars | 1.2.3 | MIT | https://github.com/GREsau/schemars |
| schemars_derive | 0.8.22 | MIT | https://github.com/GREsau/schemars |
| scopeguard | 1.2.0 | Apache-2.0 OR MIT | https://github.com/bluss/scopeguard |
| selectors | 0.38.0 | MPL-2.0 | https://github.com/servo/stylo |
| selectors | 0.41.0 | MPL-2.0 | https://github.com/servo/stylo |
| semver | 1.0.28 | Apache-2.0 OR MIT | https://github.com/dtolnay/semver |
| serde | 1.0.229 | Apache-2.0 OR MIT | https://github.com/serde-rs/serde |
| serde-untagged | 0.1.9 | Apache-2.0 OR MIT | https://github.com/dtolnay/serde-untagged |
| serde_core | 1.0.229 | Apache-2.0 OR MIT | https://github.com/serde-rs/serde |
| serde_derive | 1.0.229 | Apache-2.0 OR MIT | https://github.com/serde-rs/serde |
| serde_derive_internals | 0.29.1 | Apache-2.0 OR MIT | https://github.com/serde-rs/serde |
| serde_json | 1.0.154 | Apache-2.0 OR MIT | https://github.com/serde-rs/json |
| serde_repr | 0.1.21 | Apache-2.0 OR MIT | https://github.com/dtolnay/serde-repr |
| serde_spanned | 0.6.9 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| serde_spanned | 1.1.3 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| serde_with | 3.25.0 | Apache-2.0 OR MIT | https://github.com/jonasbb/serde_with/ |
| serde_with_macros | 3.25.0 | Apache-2.0 OR MIT | https://github.com/jonasbb/serde_with/ |
| serialize-to-javascript | 0.1.2 | Apache-2.0 OR MIT | https://github.com/chippers/serialize-to-javascript |
| serialize-to-javascript-impl | 0.1.2 | Apache-2.0 OR MIT | https://github.com/chippers/serialize-to-javascript |
| servo_arc | 0.4.3 | Apache-2.0 OR MIT | https://github.com/servo/stylo |
| servo_arc | 0.5.0 | Apache-2.0 OR MIT | https://github.com/servo/stylo |
| sha2 | 0.10.9 | Apache-2.0 OR MIT | https://github.com/RustCrypto/hashes |
| sha2 | 0.11.1 | Apache-2.0 OR MIT | https://github.com/RustCrypto/hashes |
| shlex | 2.0.1 | Apache-2.0 OR MIT | https://github.com/comex/rust-shlex |
| simd-adler32 | 0.3.10 | MIT | https://github.com/mcountryman/simd-adler32 |
| siphasher | 1.0.4 | Apache-2.0 OR MIT | https://github.com/jedisct1/rust-siphash |
| slab | 0.4.12 | MIT | https://github.com/tokio-rs/slab |
| smallvec | 1.16.6 | Apache-2.0 OR MIT | https://github.com/smallvec/smallvec |
| socket2 | 0.6.5 | Apache-2.0 OR MIT | https://github.com/rust-lang/socket2 |
| softbuffer | 0.4.8 | Apache-2.0 OR MIT | https://github.com/rust-windowing/softbuffer |
| soup3 | 0.5.0 | MIT | https://gitlab.gnome.org/World/Rust/soup3-rs |
| soup3-sys | 0.5.0 | MIT | https://gitlab.gnome.org/World/Rust/soup3-rs |
| stable_deref_trait | 1.2.1 | Apache-2.0 OR MIT | https://github.com/storyyeller/stable_deref_trait |
| static_vcruntime | 3.0.0 | Apache-2.0 OR MIT OR Zlib | https://github.com/ChrisDenton/static_vcruntime |
| string_cache | 0.9.0 | Apache-2.0 OR MIT | https://github.com/servo/string-cache |
| string_cache | 0.11.0 | Apache-2.0 OR MIT | https://github.com/servo/string-cache |
| string_cache_codegen | 0.6.1 | Apache-2.0 OR MIT | https://github.com/servo/string-cache |
| string_cache_codegen | 0.11.2 | Apache-2.0 OR MIT | https://github.com/servo/string-cache |
| strsim | 0.11.1 | MIT | https://github.com/rapidfuzz/strsim-rs |
| swift-rs | 1.0.9 | Apache-2.0 OR MIT | https://github.com/Brendonovich/swift-rs |
| syn | 1.0.109 | Apache-2.0 OR MIT | https://github.com/dtolnay/syn |
| syn | 2.0.119 | Apache-2.0 OR MIT | https://github.com/dtolnay/syn |
| syn | 3.0.10 | Apache-2.0 OR MIT | https://github.com/dtolnay/syn |
| sync_wrapper | 1.0.2 | Apache-2.0 | https://github.com/Actyx/sync_wrapper |
| synstructure | 0.14.0 | MIT | https://github.com/mystor/synstructure |
| system-deps | 6.2.2 | Apache-2.0 OR MIT | https://github.com/gdesmott/system-deps |
| tao | 0.37.3 | Apache-2.0 | https://github.com/tauri-apps/tao |
| tao-macros | 0.1.4 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tao |
| target-lexicon | 0.12.16 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/target-lexicon |
| tauri | 2.12.7 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-build | 2.7.6 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-codegen | 2.7.6 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-macros | 2.7.6 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-plugin | 2.7.4 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-plugin-dialog | 2.8.4 | Apache-2.0 OR MIT | https://github.com/tauri-apps/plugins-workspace |
| tauri-plugin-fs | 2.7.1 | Apache-2.0 OR MIT | https://github.com/tauri-apps/plugins-workspace |
| tauri-runtime | 2.12.4 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-runtime-wry | 2.12.5 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-utils | 2.10.4 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| tauri-winres | 0.3.7 | MIT | https://github.com/tauri-apps/winres |
| tempfile | 3.27.0 | Apache-2.0 OR MIT | https://github.com/Stebalien/tempfile |
| tendril | 0.5.1 | Apache-2.0 OR MIT | https://github.com/servo/html5ever |
| thiserror | 1.0.69 | Apache-2.0 OR MIT | https://github.com/dtolnay/thiserror |
| thiserror | 2.0.21 | Apache-2.0 OR MIT | https://github.com/dtolnay/thiserror |
| thiserror-impl | 1.0.69 | Apache-2.0 OR MIT | https://github.com/dtolnay/thiserror |
| thiserror-impl | 2.0.21 | Apache-2.0 OR MIT | https://github.com/dtolnay/thiserror |
| time | 0.3.55 | Apache-2.0 OR MIT | https://github.com/time-rs/time |
| time-core | 0.1.9 | Apache-2.0 OR MIT | https://github.com/time-rs/time |
| time-macros | 0.2.32 | Apache-2.0 OR MIT | https://github.com/time-rs/time |
| tinystr | 0.8.5 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| tinyvec | 1.13.3 | Apache-2.0 OR MIT OR Zlib | https://github.com/Lokathor/tinyvec |
| tokio | 1.54.1 | MIT | https://github.com/tokio-rs/tokio |
| tokio-util | 0.7.20 | MIT | https://github.com/tokio-rs/tokio |
| toml | 0.8.23 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml | 1.2.2+spec-1.1.0 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_datetime | 0.6.11 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_datetime | 1.1.3+spec-1.1.0 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_edit | 0.19.15 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_edit | 0.20.7 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_edit | 0.22.27 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_edit | 0.25.20+spec-1.1.0 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_parser | 1.1.6+spec-1.1.0 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_write | 0.1.2 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| toml_writer | 1.2.0+spec-1.1.0 | Apache-2.0 OR MIT | https://github.com/toml-rs/toml |
| tower | 0.5.3 | MIT | https://github.com/tower-rs/tower |
| tower-http | 0.6.11 | MIT | https://github.com/tower-rs/tower-http |
| tower-layer | 0.3.3 | MIT | https://github.com/tower-rs/tower |
| tower-service | 0.3.3 | MIT | https://github.com/tower-rs/tower |
| tracing | 0.1.44 | MIT | https://github.com/tokio-rs/tracing |
| tracing-core | 0.1.36 | MIT | https://github.com/tokio-rs/tracing |
| tray-icon | 0.25.1 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tray-icon |
| try-lock | 0.2.5 | MIT | https://github.com/seanmonstar/try-lock |
| typeid | 1.0.3 | Apache-2.0 OR MIT | https://github.com/dtolnay/typeid |
| typenum | 1.20.1 | Apache-2.0 OR MIT | https://github.com/paholg/typenum |
| unicode-ident | 1.0.27 | (Apache-2.0 OR MIT) AND Unicode-3.0 | https://github.com/dtolnay/unicode-ident |
| unicode-segmentation | 1.13.3 | Apache-2.0 OR MIT | https://github.com/unicode-rs/unicode-segmentation |
| url | 2.5.9 | Apache-2.0 OR MIT | https://github.com/servo/rust-url |
| urlpattern | 0.6.0 | MIT | https://github.com/denoland/rust-urlpattern |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/utf8_iter |
| utf_types | 1.0.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/utf_types |
| uuid | 1.29.3 | Apache-2.0 OR MIT | https://github.com/uuid-rs/uuid |
| version-compare | 0.2.1 | MIT | https://gitlab.com/timvisee/version-compare |
| version_check | 0.9.5 | Apache-2.0 OR MIT | https://github.com/SergioBenitez/version_check |
| vswhom | 0.1.0 | MIT | https://github.com/nabijaczleweli/vswhom.rs |
| vswhom-sys | 0.1.3 | MIT | https://github.com/nabijaczleweli/vswhom-sys.rs |
| walkdir | 2.5.1 | MIT OR Unlicense | https://github.com/BurntSushi/walkdir |
| want | 0.3.2 | MIT | https://github.com/seanmonstar/want |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT | https://github.com/bytecodealliance/wasi |
| wasip2 | 1.0.4+wasi-0.2.12 | Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT | https://github.com/bytecodealliance/wasi-rs |
| wasm-bindgen | 0.2.130 | Apache-2.0 OR MIT | https://github.com/wasm-bindgen/wasm-bindgen |
| wasm-bindgen-futures | 0.4.80 | Apache-2.0 OR MIT | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures |
| wasm-bindgen-macro | 0.2.130 | Apache-2.0 OR MIT | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| wasm-bindgen-macro-support | 0.2.130 | Apache-2.0 OR MIT | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| wasm-bindgen-shared | 0.2.130 | Apache-2.0 OR MIT | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| wasm-streams | 0.5.0 | Apache-2.0 OR MIT | https://github.com/MattiasBuelens/wasm-streams/ |
| web-sys | 0.3.107 | Apache-2.0 OR MIT | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| web-time | 1.1.0 | Apache-2.0 OR MIT | https://github.com/daxpedda/web-time |
| web_atoms | 0.2.6 | Apache-2.0 OR MIT | https://github.com/servo/html5ever |
| web_atoms | 0.3.0 | Apache-2.0 OR MIT | https://github.com/servo/html5ever |
| webkit2gtk | 2.0.2 | MIT | https://github.com/tauri-apps/webkit2gtk-rs |
| webkit2gtk-sys | 2.0.2 | MIT | https://github.com/tauri-apps/webkit2gtk-rs |
| webview2-com | 0.39.1 | MIT | https://github.com/wravery/webview2-rs |
| webview2-com-macros | 0.8.1 | MIT | https://github.com/wravery/webview2-rs |
| webview2-com-sys | 0.39.1 | MIT | https://github.com/wravery/webview2-rs |
| winapi | 0.3.9 | Apache-2.0 OR MIT | https://github.com/retep998/winapi-rs |
| winapi-i686-pc-windows-gnu | 0.4.0 | Apache-2.0 OR MIT | https://github.com/retep998/winapi-rs |
| winapi-util | 0.1.11 | MIT OR Unlicense | https://github.com/BurntSushi/winapi-util |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | Apache-2.0 OR MIT | https://github.com/retep998/winapi-rs |
| window-vibrancy | 0.8.1 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri-plugin-vibrancy |
| windows | 0.62.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-collections | 0.3.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-core | 0.62.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-future | 0.3.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-implement | 0.60.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-interface | 0.59.3 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-link | 0.2.1 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-numerics | 0.3.1 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-result | 0.4.1 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-strings | 0.5.1 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-sys | 0.45.0 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-sys | 0.61.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-targets | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-threading | 0.2.1 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows-version | 0.1.7 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows_aarch64_gnullvm | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows_aarch64_msvc | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows_i686_gnu | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows_i686_msvc | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows_x86_64_gnu | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows_x86_64_gnullvm | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| windows_x86_64_msvc | 0.42.2 | Apache-2.0 OR MIT | https://github.com/microsoft/windows-rs |
| winnow | 0.5.40 | MIT | https://github.com/winnow-rs/winnow |
| winnow | 0.7.15 | MIT | https://github.com/winnow-rs/winnow |
| winnow | 1.0.5 | MIT | https://github.com/winnow-rs/winnow |
| winreg | 0.56.0 | MIT | https://github.com/gentoo90/winreg-rs |
| wit-bindgen | 0.57.1 | Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT | https://github.com/bytecodealliance/wit-bindgen |
| writeable | 0.6.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| wry | 0.57.3 | Apache-2.0 OR MIT | https://github.com/tauri-apps/wry |
| x11 | 2.21.0 | MIT | https://github.com/AltF02/x11-rs.git |
| x11-dl | 2.21.0 | MIT | https://github.com/AltF02/x11-rs.git |
| yoke | 0.8.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| yoke-derive | 0.8.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerofrom | 0.1.8 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerofrom-derive | 0.1.8 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerotrie | 0.2.5 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerovec | 0.11.9 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerovec-derive | 0.11.7 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zlib-rs | 0.6.8 | Zlib | https://github.com/trifectatechfoundation/zlib-rs |
| zmij | 1.0.23 | MIT | https://github.com/dtolnay/zmij |

Full license texts for Rust crates: generate with `cargo about` or read each crate's LICENSE files (release step; see docs/legal-audit.md).

## npm packages (production, bundled into the UI)

| Package | License | Repository |
|---|---|---|
| @fontsource-variable/inter@5.3.0 | OFL-1.1 | https://github.com/fontsource/font-files |
| @jridgewell/gen-mapping@0.3.13 | MIT | https://github.com/jridgewell/sourcemaps |
| @jridgewell/remapping@2.3.5 | MIT | https://github.com/jridgewell/sourcemaps |
| @jridgewell/resolve-uri@3.1.3 | MIT | https://github.com/jridgewell/resolve-uri |
| @jridgewell/sourcemap-codec@1.6.0 | MIT | https://github.com/jridgewell/sourcemaps |
| @jridgewell/trace-mapping@0.3.31 | MIT | https://github.com/jridgewell/sourcemaps |
| @lucide/svelte@1.78.0 | ISC | https://github.com/lucide-icons/lucide |
| @sveltejs/acorn-typescript@1.0.13 | MIT | https://github.com/sveltejs/acorn-typescript |
| @tauri-apps/api@2.12.5 | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| @types/estree@1.0.10 | MIT | https://github.com/DefinitelyTyped/DefinitelyTyped |
| @types/trusted-types@2.0.7 | MIT | https://github.com/DefinitelyTyped/DefinitelyTyped |
| @vscode/diff@0.0.2-145 | MIT | https://github.com/microsoft/vscode-packages |
| acorn@8.19.0 | MIT | https://github.com/acornjs/acorn |
| aria-query@5.3.1 | Apache-2.0 | https://github.com/A11yance/aria-query |
| axobject-query@4.1.0 | Apache-2.0 | https://github.com/A11yance/axobject-query |
| clsx@2.1.1 | MIT | https://github.com/lukeed/clsx |
| devalue@5.9.4 | MIT | https://github.com/sveltejs/devalue |
| dompurify@3.4.17 | (MPL-2.0 OR Apache-2.0) | https://github.com/cure53/DOMPurify |
| esm-env@1.2.2 | MIT | https://github.com/benmccann/esm-env |
| esrap@2.4.2 | MIT | https://github.com/sveltejs/esrap |
| is-reference@3.0.3 | MIT | https://github.com/Rich-Harris/is-reference |
| locate-character@3.0.0 | MIT | git+https://gitlab.com/Rich-Harris/locate-character |
| magic-string@0.30.21 | MIT | https://github.com/Rich-Harris/magic-string |
| marked@14.0.0 | MIT | https://github.com/markedjs/marked |
| monaco-editor@0.58.0 | MIT | https://github.com/microsoft/monaco-editor |
| smol-toml@1.9.1 | BSD-3-Clause | https://github.com/squirrelchat/smol-toml |
| svelte@5.59.1 | MIT | https://github.com/sveltejs/svelte |
| uplot@1.6.32 | MIT | https://github.com/leeoniya/uPlot |
| zimmerframe@1.1.5 | MIT | https://github.com/sveltejs/zimmerframe |

Monaco Editor additionally ships `ThirdPartyNotices.txt` (bundled VS Code components); include it with releases.

### License texts (npm)

**Applies to:** @fontsource-variable/inter@5.3.0

```text
Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter) Inter-Italic[opsz,wght].ttf: Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

**Applies to:** @jridgewell/gen-mapping@0.3.13, @jridgewell/remapping@2.3.5, @jridgewell/sourcemap-codec@1.6.0, @jridgewell/trace-mapping@0.3.31

```text
Copyright 2024 Justin Ridgewell <justin@ridgewell.name>

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

**Applies to:** @jridgewell/resolve-uri@3.1.3

```text
Copyright 2019 Justin Ridgewell <jridgewell@google.com>

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

**Applies to:** @lucide/svelte@1.78.0

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

**Applies to:** @sveltejs/acorn-typescript@1.0.13

```text
MIT License

Copyright (c) 2022 Tyreal Hu
Copyright (c) 2025 The Svelte Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

**Applies to:** @tauri-apps/api@2.12.5

```text
MIT License

Copyright (c) 2017 - Present Tauri Apps Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

**Applies to:** @types/estree@1.0.10, @types/trusted-types@2.0.7, @vscode/diff@0.0.2-145

```text
MIT License

    Copyright (c) Microsoft Corporation.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE
```

**Applies to:** acorn@8.19.0

```text
MIT License

Copyright (C) 2012-2022 by various contributors (see AUTHORS)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

**Applies to:** aria-query@5.3.1, axobject-query@4.1.0

```text
Apache License
Version 2.0, January 2004
http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

"License" shall mean the terms and conditions for use, reproduction,
and distribution as defined by Sections 1 through 9 of this document.

"Licensor" shall mean the copyright owner or entity authorized by
the copyright owner that is granting the License.

"Legal Entity" shall mean the union of the acting entity and all
other entities that control, are controlled by, or are under common
control with that entity. For the purposes of this definition,
"control" means (i) the power, direct or indirect, to cause the
direction or management of such entity, whether by contract or
otherwise, or (ii) ownership of fifty percent (50%) or more of the
outstanding shares, or (iii) beneficial ownership of such entity.

"You" (or "Your") shall mean an individual or Legal Entity
exercising permissions granted by this License.

"Source" form shall mean the preferred form for making modifications,
including but not limited to software source code, documentation
source, and configuration files.

"Object" form shall mean any form resulting from mechanical
transformation or translation of a Source form, including but
not limited to compiled object code, generated documentation,
and conversions to other media types.

"Work" shall mean the work of authorship, whether in Source or
Object form, made available under the License, as indicated by a
copyright notice that is included in or attached to the work
(an example is provided in the Appendix below).

"Derivative Works" shall mean any work, whether in Source or Object
form, that is based on (or derived from) the Work and for which the
editorial revisions, annotations, elaborations, or other modifications
represent, as a whole, an original work of authorship. For the purposes
of this License, Derivative Works shall not include works that remain
separable from, or merely link (or bind by name) to the interfaces of,
the Work and Derivative Works thereof.

"Contribution" shall mean any work of authorship, including
the original version of the Work and any modifications or additions
to that Work or Derivative Works thereof, that is intentionally
submitted to Licensor for inclusion in the Work by the copyright owner
or by an individual or Legal Entity authorized to submit on behalf of
the copyright owner. For the purposes of this definition, "submitted"
means any form of electronic, verbal, or written communication sent
to the Licensor or its representatives, including but not limited to
communication on electronic mailing lists, source code control systems,
and issue tracking systems that are managed by, or on behalf of, the
Licensor for the purpose of discussing and improving the Work, but
excluding communication that is conspicuously marked or otherwise
designated in writing by the copyright owner as "Not a Contribution."

"Contributor" shall mean Licensor and any individual or Legal Entity
on behalf of whom a Contribution has been received by Licensor and
subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of
this License, each Contributor hereby grants to You a perpetual,
worldwide, non-exclusive, no-charge, royalty-free, irrevocable
copyright license to reproduce, prepare Derivative Works of,
publicly display, publicly perform, sublicense, and distribute the
Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of
this License, each Contributor hereby grants to You a perpetual,
worldwide, non-exclusive, no-charge, royalty-free, irrevocable
(except as stated in this section) patent license to make, have made,
use, offer to sell, sell, import, and otherwise transfer the Work,
where such license applies only to those patent claims licensable
by such Contributor that are necessarily infringed by their
Contribution(s) alone or by combination of their Contribution(s)
with the Work to which such Contribution(s) was submitted. If You
institute patent litigation against any entity (including a
cross-claim or counterclaim in a lawsuit) alleging that the Work
or a Contribution incorporated within the Work constitutes direct
or contributory patent infringement, then any patent licenses
granted to You under this License for that Work shall terminate
as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the
Work or Derivative Works thereof in any medium, with or without
modifications, and in Source or Object form, provided that You
meet the following conditions:

(a) You must give any other recipients of the Work or
Derivative Works a copy of this License; and

(b) You must cause any modified files to carry prominent notices
stating that You changed the files; and

(c) You must retain, in the Source form of any Derivative Works
that You distribute, all copyright, patent, trademark, and
attribution notices from the Source form of the Work,
excluding those notices that do not pertain to any part of
the Derivative Works; and

(d) If the Work includes a "NOTICE" text file as part of its
distribution, then any Derivative Works that You distribute must
include a readable copy of the attribution notices contained
within such NOTICE file, excluding those notices that do not
pertain to any part of the Derivative Works, in at least one
of the following places: within a NOTICE text file distributed
as part of the Derivative Works; within the Source form or
documentation, if provided along with the Derivative Works; or,
within a display generated by the Derivative Works, if and
wherever such third-party notices normally appear. The contents
of the NOTICE file are for informational purposes only and
do not modify the License. You may add Your own attribution
notices within Derivative Works that You distribute, alongside
or as an addendum to the NOTICE text from the Work, provided
that such additional attribution notices cannot be construed
as modifying the License.

You may add Your own copyright statement to Your modifications and
may provide additional or different license terms and conditions
for use, reproduction, or distribution of Your modifications, or
for any such Derivative Works as a whole, provided Your use,
reproduction, and distribution of the Work otherwise complies with
the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise,
any Contribution intentionally submitted for inclusion in the Work
by You to the Licensor shall be under the terms and conditions of
this License, without any additional terms or conditions.
Notwithstanding the above, nothing herein shall supersede or modify
the terms of any separate license agreement you may have executed
with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade
names, trademarks, service marks, or product names of the Licensor,
except as required for reasonable and customary use in describing the
origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or
agreed to in writing, Licensor provides the Work (and each
Contributor provides its Contributions) on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
implied, including, without limitation, any warranties or conditions
of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
PARTICULAR PURPOSE. You are solely responsible for determining the
appropriateness of using or redistributing the Work and assume any
risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory,
whether in tort (including negligence), contract, or otherwise,
unless required by applicable law (such as deliberate and grossly
negligent acts) or agreed to in writing, shall any Contributor be
liable to You for damages, including any direct, indirect, special,
incidental, or consequential damages of any character arising as a
result of this License or out of the use or inability to use the
Work (including but not limited to damages for loss of goodwill,
work stoppage, computer failure or malfunction, or any and all
other commercial damages or losses), even if such Contributor
has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing
the Work or Derivative Works thereof, You may choose to offer,
and charge a fee for, acceptance of support, warranty, indemnity,
or other liability obligations and/or rights consistent with this
License. However, in accepting such obligations, You may act only
on Your own behalf and on Your sole responsibility, not on behalf
of any other Contributor, and only if You agree to indemnify,
defend, and hold each Contributor harmless for any liability
incurred by, or claims asserted against, such Contributor by reason
of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS

APPENDIX: How to apply the Apache License to your work.

To apply the Apache License to your work, attach the following
boilerplate notice, with the fields enclosed by brackets "{}"
replaced with your own identifying information. (Don't include
the brackets!)  The text should be enclosed in the appropriate
comment syntax for the file format. We also recommend that a
file or class name and description of purpose be included on the
same "printed page" as the copyright notice for easier
identification within third-party archives.

Copyright 2020 A11yance

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

**Applies to:** clsx@2.1.1

```text
MIT License

Copyright (c) Luke Edwards <luke.edwards05@gmail.com> (lukeed.com)

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

**Applies to:** devalue@5.9.4

```text
Copyright (c) 2018-19 [these people](https://github.com/rich-harris/devalue/graphs/contributors)

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

**Applies to:** dompurify@3.4.17

```text
Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
```

**Applies to:** esm-env@1.2.2

```text
Copyright 2022 Benjamin McCann

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the “Software”), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED “AS IS”, WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

**Applies to:** esrap@2.4.2

```text
Copyright (c) 2023-2025 [these people](https://github.com/sveltejs/esrap/graphs/contributors)

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

**Applies to:** magic-string@0.30.21

```text
Copyright 2018 Rich Harris

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

**Applies to:** marked@14.0.0

```text
# License information

## Contribution License Agreement

If you contribute code to this project, you are implicitly allowing your code
to be distributed under the MIT license. You are also implicitly verifying that
all code is your original work. `</legalese>`

## Marked

Copyright (c) 2018+, MarkedJS (https://github.com/markedjs/)
Copyright (c) 2011-2018, Christopher Jeffrey (https://github.com/chjj/)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

## Markdown

Copyright © 2004, John Gruber
http://daringfireball.net/
All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
* Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
* Neither the name “Markdown” nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

This software is provided by the copyright holders and contributors “as is” and any express or implied warranties, including, but not limited to, the implied warranties of merchantability and fitness for a particular purpose are disclaimed. In no event shall the copyright owner or contributors be liable for any direct, indirect, incidental, special, exemplary, or consequential damages (including, but not limited to, procurement of substitute goods or services; loss of use, data, or profits; or business interruption) however caused and on any theory of liability, whether in contract, strict liability, or tort (including negligence or otherwise) arising in any way out of the use of this software, even if advised of the possibility of such damage.
```

**Applies to:** monaco-editor@0.58.0

```text
The MIT License (MIT)

Copyright (c) 2016 - present Microsoft Corporation

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

**Applies to:** smol-toml@1.9.1

```text
Copyright (c) Squirrel Chat et al., All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software without
   specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

**Applies to:** svelte@5.59.1

```text
Copyright (c) 2016-2025 [Svelte Contributors](https://github.com/sveltejs/svelte/graphs/contributors)

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

**Applies to:** uplot@1.6.32

```text
The MIT License (MIT)

Copyright (c) 2022 Leon Sorokin

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

**Applies to:** zimmerframe@1.1.5

```text
MIT License

Copyright (c) 2023 [these people](https://github.com/Rich-Harris/zimmerframe/graphs/contributors)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
