# Third-party materials

Cargo packages for the three desktop targets, including build dependencies. Each row links to the published version and its notices. Duplicate license files share the same content digest.

Where a crate omits the license text at its root, [reviewed mappings](licenses/reviewed.json) record the specific version, declared license, selected option, source and text digest. The Apache option uses the standard Apache 2.0 text. The Objective-C bindings also link to their [workspace notice](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md).

**dispatch 0.2.0 (macOS)** is an indirect dependency. The [crate manifest](https://docs.rs/crate/dispatch/0.2.0/source/Cargo.toml.orig) names Steven Sheldon and declares MIT. The crate archive lacks a separate license file. The [supplemental MIT text](licenses/objc2-MIT.txt) comes from the same author's [Objective-C bindings](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt).

Shunying's source tree includes dependency metadata and notices only for this crate. If you redistribute dispatch source, substantial portions of it, or a binary incorporating it, verify the applicable copyright and MIT permission notices and include them with that distribution.

System frameworks, GTK, libportal, PipeWire, libpulse, X11, Tesseract, FFmpeg, focr and OCR weights are external. See [NOTICE](NOTICE.txt).

| Package | Target | Declared license | Notices |
|---|---|---|---|
| [ab_glyph-0.2.33](https://crates.io/crates/ab_glyph/0.2.33) | Linux | Apache-2.0 | [LICENSE](licenses/a6cba85bc92e0cff.txt) |
| [ab_glyph_rasterizer-0.1.10](https://crates.io/crates/ab_glyph_rasterizer/0.1.10) | Linux | Apache-2.0 | [LICENSE](licenses/a6cba85bc92e0cff.txt) |
| [accesskit-0.25.2](https://crates.io/crates/accesskit/0.25.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/accesskit/0.25.2/source/Cargo.toml) |
| [accesskit_atspi_common-0.21.2](https://crates.io/crates/accesskit_atspi_common/0.21.2) | Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/accesskit_atspi_common/0.21.2/source/Cargo.toml) |
| [accesskit_consumer-0.39.3](https://crates.io/crates/accesskit_consumer/0.39.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/accesskit_consumer/0.39.3/source/Cargo.toml) |
| [accesskit_macos-0.27.3](https://crates.io/crates/accesskit_macos/0.27.3) | macOS | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/accesskit_macos/0.27.3/source/Cargo.toml) |
| [accesskit_unix-0.24.2](https://crates.io/crates/accesskit_unix/0.24.2) | Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/accesskit_unix/0.24.2/source/Cargo.toml) |
| [accesskit_windows-0.35.3](https://crates.io/crates/accesskit_windows/0.35.3) | Windows | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/accesskit_windows/0.35.3/source/Cargo.toml) |
| [accesskit_winit-0.34.3](https://crates.io/crates/accesskit_winit/0.34.3) | macOS, Windows, Linux | Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/accesskit_winit/0.34.3/source/Cargo.toml) |
| [adler2-2.0.1](https://crates.io/crates/adler2/2.0.1) | macOS, Windows, Linux | 0BSD OR MIT OR Apache-2.0 | [LICENSE-0BSD](licenses/861399f8c21c042b.txt) · [LICENSE-APACHE](licenses/8ada45cd9f843acf.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [adler32furious-0.1.3](https://crates.io/crates/adler32furious/0.1.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/c6596eb7be8581c1.txt) · [LICENSE-MIT](licenses/3f4bdfb84e8b969f.txt) |
| [ahash-0.8.17](https://crates.io/crates/ahash/0.8.17) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/0444c6991eead682.txt) |
| [aho-corasick-1.1.5](https://crates.io/crates/aho-corasick/1.1.5) | macOS, Windows, Linux | Unlicense OR MIT | [COPYING](licenses/01c266bced4a434d.txt) · [LICENSE-MIT](licenses/0f96a83840e146e4.txt) · [UNLICENSE](licenses/7e12e5df4bae12cb.txt) |
| [archmage-0.9.33](https://crates.io/crates/archmage/0.9.33) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/53ea932a868f6b0e.txt) · [LICENSE-MIT](licenses/ea17bff5189bc1a3.txt) |
| [archmage-macros-0.9.33](https://crates.io/crates/archmage-macros/0.9.33) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/53ea932a868f6b0e.txt) · [LICENSE-MIT](licenses/ea17bff5189bc1a3.txt) |
| [arrayref-0.3.9](https://crates.io/crates/arrayref/0.3.9) | Linux | BSD-2-Clause | [LICENSE](licenses/1bc7e6f475b3ec99.txt) |
| [arrayvec-0.7.9](https://crates.io/crates/arrayvec/0.7.9) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/4da95ec4ecb65b73.txt) |
| [as-raw-xcb-connection-1.0.1](https://crates.io/crates/as-raw-xcb-connection/1.0.1) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/9520ccef8aacc5e4.txt) |
| [async-broadcast-0.7.2](https://crates.io/crates/async-broadcast/0.7.2) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/e4705ddab847449a.txt) · [LICENSE-MIT](licenses/24e5860bf589d850.txt) |
| [async-channel-2.5.0](https://crates.io/crates/async-channel/2.5.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [async-executor-1.14.1](https://crates.io/crates/async-executor/1.14.1) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [async-io-2.7.0](https://crates.io/crates/async-io/2.7.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [async-lock-3.5.0](https://crates.io/crates/async-lock/3.5.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [async-process-2.6.0](https://crates.io/crates/async-process/2.6.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [async-recursion-1.2.0](https://crates.io/crates/async-recursion/1.2.0) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/b8601fc79bdf8d80.txt) · [LICENSE-MIT](licenses/cdbd06e25b8c9c5d.txt) |
| [async-signal-0.2.15](https://crates.io/crates/async-signal/0.2.15) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [async-task-4.8.0](https://crates.io/crates/async-task/4.8.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [async-trait-0.1.96](https://crates.io/crates/async-trait/0.1.96) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [atomic-waker-1.1.2](https://crates.io/crates/atomic-waker/1.1.2) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) · [LICENSE-THIRD-PARTY](licenses/6226d0632e2e1a80.txt) |
| [atspi-0.29.0](https://crates.io/crates/atspi/0.29.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE2.txt](licenses/50e6751797c50ded.txt) · [LICENSE-MIT.txt](licenses/a94bf521d21b7db9.txt) |
| [atspi-common-0.13.0](https://crates.io/crates/atspi-common/0.13.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE2.txt](licenses/50e6751797c50ded.txt) · [LICENSE-MIT.txt](licenses/a94bf521d21b7db9.txt) |
| [atspi-proxies-0.13.0](https://crates.io/crates/atspi-proxies/0.13.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE2.txt](licenses/50e6751797c50ded.txt) · [LICENSE-MIT.txt](licenses/a94bf521d21b7db9.txt) |
| [autocfg-1.5.2](https://crates.io/crates/autocfg/1.5.2) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/27995d58ad5c1145.txt) |
| [bitflags-1.3.2](https://crates.io/crates/bitflags/1.3.2) | macOS | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [bitflags-2.13.4](https://crates.io/crates/bitflags/2.13.4) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [block-buffer-0.12.3](https://crates.io/crates/block-buffer/0.12.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a9040321c3712d8f.txt) · [LICENSE-MIT](licenses/98181e7249d0c017.txt) |
| [block2-0.5.1](https://crates.io/crates/block2/0.5.1) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [block2-0.6.2](https://crates.io/crates/block2/0.6.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [blocking-1.7.0](https://crates.io/crates/blocking/1.7.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [bytemuck-1.25.2](https://crates.io/crates/bytemuck/1.25.2) | macOS, Windows, Linux | Zlib OR Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/e3ba223bb1423f0a.txt) · [LICENSE-MIT](licenses/9df9ba60a11af705.txt) · [LICENSE-ZLIB](licenses/84b34dd7608f7fb9.txt) |
| [bytemuck_derive-1.12.1](https://crates.io/crates/bytemuck_derive/1.12.1) | macOS, Windows, Linux | Zlib OR Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/e3ba223bb1423f0a.txt) · [LICENSE-MIT](licenses/9df9ba60a11af705.txt) · [LICENSE-ZLIB](licenses/84b34dd7608f7fb9.txt) |
| [byteorder-lite-0.1.0](https://crates.io/crates/byteorder-lite/0.1.0) | macOS, Windows, Linux | Unlicense OR MIT | [LICENSE-MIT](licenses/0f96a83840e146e4.txt) · [UNLICENSE](licenses/7e12e5df4bae12cb.txt) |
| [calloop-0.13.0](https://crates.io/crates/calloop/0.13.0) | Linux | MIT | [LICENSE.txt](licenses/4b71658d3410d813.txt) |
| [calloop-wayland-source-0.3.0](https://crates.io/crates/calloop-wayland-source/0.3.0) | Linux | MIT | [LICENSE.txt](licenses/e7ed841a425ba764.txt) |
| [cc-1.17.0](https://crates.io/crates/cc/1.17.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/378f5840b258e277.txt) |
| [cfg-if-1.0.5](https://crates.io/crates/cfg-if/1.0.5) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/378f5840b258e277.txt) |
| [cfg_aliases-0.2.2](https://crates.io/crates/cfg_aliases/0.2.2) | macOS, Windows, Linux | MIT | [LICENSE](licenses/31b94860253d8ec7.txt) · [NOTICES.md](licenses/1e2b7ade3fb22813.txt) |
| [chrono-0.4.46](https://crates.io/crates/chrono/0.4.46) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE.txt](licenses/946c9835d8034d24.txt) |
| [codepage-437-0.1.0](https://crates.io/crates/codepage-437/0.1.0) | macOS, Windows, Linux | MIT | [LICENSE](licenses/88f90e4a629df87b.txt) |
| [concurrent-queue-2.5.0](https://crates.io/crates/concurrent-queue/2.5.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [const-oid-0.10.3](https://crates.io/crates/const-oid/0.10.3) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a9040321c3712d8f.txt) · [LICENSE-MIT](licenses/73b9dc2e79c73089.txt) |
| [const-random-0.1.20](https://crates.io/crates/const-random/0.1.20) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/ff8f68cb076caf8c.txt) |
| [const-random-macro-0.1.18](https://crates.io/crates/const-random-macro/0.1.18) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/ff8f68cb076caf8c.txt) |
| [core-foundation-0.9.4](https://crates.io/crates/core-foundation/0.9.4) | macOS | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/62065228e42caebc.txt) |
| [core-foundation-sys-0.8.7](https://crates.io/crates/core-foundation-sys/0.8.7) | macOS | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/62065228e42caebc.txt) |
| [core-graphics-0.23.2](https://crates.io/crates/core-graphics/0.23.2) | macOS | MIT OR Apache-2.0 | [COPYRIGHT](licenses/ec82b96487e9e778.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/62065228e42caebc.txt) |
| [core-graphics-types-0.1.3](https://crates.io/crates/core-graphics-types/0.1.3) | macOS | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/62065228e42caebc.txt) |
| [core_detect-1.0.0](https://crates.io/crates/core_detect/1.0.0) | Windows, Linux | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/769f80b5bcb42ed0.txt) · [LICENSE-MIT](licenses/8569ebf6bf52937b.txt) |
| [cpufeatures-0.3.2](https://crates.io/crates/cpufeatures/0.3.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a9040321c3712d8f.txt) · [LICENSE-MIT](licenses/73b9dc2e79c73089.txt) |
| [cpui-0.5.0](https://crates.io/crates/cpui/0.5.0) | macOS, Windows, Linux | Apache-2.0 | [LICENSE](licenses/89a9cb2b03db7fb1.txt) · [NOTICE](licenses/41bfbf2e6d557a3b.txt) |
| [cpui-icons-0.5.0](https://crates.io/crates/cpui-icons/0.5.0) | macOS, Windows, Linux | Apache-2.0 | [LICENSE](licenses/89a9cb2b03db7fb1.txt) · [NOTICE](licenses/41bfbf2e6d557a3b.txt) |
| [cpui-render-0.5.0](https://crates.io/crates/cpui-render/0.5.0) | macOS, Windows, Linux | Apache-2.0 | [LICENSE](licenses/89a9cb2b03db7fb1.txt) · [NOTICE](licenses/41bfbf2e6d557a3b.txt) |
| [crc32fast-1.5.6](https://crates.io/crates/crc32fast/1.5.6) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/c6596eb7be8581c1.txt) · [LICENSE-MIT](licenses/61d383b05b87d78f.txt) |
| [crossbeam-channel-0.5.17](https://crates.io/crates/crossbeam-channel/0.5.17) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/5734ed989dfca1f6.txt) · [LICENSE-THIRD-PARTY](licenses/b16db96b93b1d7cf.txt) |
| [crossbeam-deque-0.8.8](https://crates.io/crates/crossbeam-deque/0.8.8) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/5734ed989dfca1f6.txt) |
| [crossbeam-epoch-0.9.21](https://crates.io/crates/crossbeam-epoch/0.9.21) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/5734ed989dfca1f6.txt) |
| [crossbeam-utils-0.8.23](https://crates.io/crates/crossbeam-utils/0.8.23) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/5734ed989dfca1f6.txt) |
| [crunchy-0.2.4](https://crates.io/crates/crunchy/0.2.4) | Linux | MIT | [LICENSE](licenses/3eab77734a181b2a.txt) |
| [crypto-common-0.2.2](https://crates.io/crates/crypto-common/0.2.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a9040321c3712d8f.txt) · [LICENSE-MIT](licenses/d2e7ec5355c96eea.txt) |
| [csv-1.4.0](https://crates.io/crates/csv/1.4.0) | macOS, Windows, Linux | Unlicense/MIT | [COPYING](licenses/01c266bced4a434d.txt) · [LICENSE-MIT](licenses/0f96a83840e146e4.txt) · [UNLICENSE](licenses/7e12e5df4bae12cb.txt) |
| [csv-core-0.1.13](https://crates.io/crates/csv-core/0.1.13) | macOS, Windows, Linux | Unlicense/MIT | [COPYING](licenses/01c266bced4a434d.txt) · [LICENSE-MIT](licenses/0f96a83840e146e4.txt) · [UNLICENSE](licenses/7e12e5df4bae12cb.txt) |
| [ctor-0.10.1](https://crates.io/crates/ctor/0.10.1) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a8ad31b1c3f40dca.txt) · [LICENSE-MIT](licenses/bccaa8b6c09f94e8.txt) |
| [cursor-icon-1.2.0](https://crates.io/crates/cursor-icon/1.2.0) | macOS, Windows, Linux | MIT OR Apache-2.0 OR Zlib | [LICENSE-APACHE](licenses/b59affd015e517ed.txt) · [LICENSE-MIT](licenses/c138726a726ac37b.txt) · [LICENSE-ZLIB](licenses/01e533bd94e8f1c3.txt) |
| [digest-0.11.3](https://crates.io/crates/digest/0.11.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a9040321c3712d8f.txt) · [LICENSE-MIT](licenses/af59cea35d7f5e27.txt) |
| [dispatch-0.2.0](https://crates.io/crates/dispatch/0.2.0) | macOS | MIT | [supplemental MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748) |
| [dispatch2-0.3.1](https://crates.io/crates/dispatch2/0.3.1) | macOS | Zlib OR Apache-2.0 OR MIT | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/dispatch2/0.3.1/source/Cargo.toml) · [workspace](licenses/objc2-LICENSE.md) |
| [displaydoc-0.2.7](https://crates.io/crates/displaydoc/0.2.7) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [dlib-0.5.3](https://crates.io/crates/dlib/0.5.3) | Linux | MIT | [LICENSE.txt](licenses/10e5daea68c3ab7d.txt) |
| [downcast-rs-1.2.1](https://crates.io/crates/downcast-rs/1.2.1) | Linux | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/8173d5c29b4f956d.txt) · [LICENSE-MIT](licenses/fb252fecf98d9af8.txt) |
| [dpi-0.1.2](https://crates.io/crates/dpi/0.1.2) | macOS, Windows, Linux | Apache-2.0 AND MIT | [LICENSE](licenses/6dc0e068dcf3a5bc.txt) · [LICENSE-LIBM-MIT](licenses/9eff396a99bafd20.txt) |
| [dtor-0.8.1](https://crates.io/crates/dtor/0.8.1) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a8ad31b1c3f40dca.txt) · [LICENSE-MIT](licenses/bccaa8b6c09f94e8.txt) |
| [either-1.19.0](https://crates.io/crates/either/1.19.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/7576269ea71f767b.txt) |
| [encoding_rs-0.8.44](https://crates.io/crates/encoding_rs/0.8.44) | macOS, Windows, Linux | (Apache-2.0 OR MIT) AND BSD-3-Clause | [COPYRIGHT](licenses/11789f45bb180841.txt) · [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/3fa4ca83dcc92378.txt) · [LICENSE-WHATWG](licenses/838118388fe5c2e7.txt) |
| [endi-1.1.1](https://crates.io/crates/endi/1.1.1) | Linux | MIT | [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [enough-0.4.5](https://crates.io/crates/enough/0.4.5) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/enough/0.4.5/source/Cargo.toml) |
| [enumflags2-0.7.12](https://crates.io/crates/enumflags2/0.7.12) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/41ba8a366e4129d0.txt) · [LICENSE-MIT](licenses/2e3edd2716fb1561.txt) |
| [enumflags2_derive-0.7.12](https://crates.io/crates/enumflags2_derive/0.7.12) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/68d7c3ae5b131ec5.txt) · [LICENSE-MIT](licenses/d13669f0eaff9b70.txt) |
| [equivalent-1.0.3](https://crates.io/crates/equivalent/1.0.3) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/7365cc8878a1d7ce.txt) |
| [errno-0.3.15](https://crates.io/crates/errno/0.3.15) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/8764a597675778dd.txt) |
| [event-listener-5.4.2](https://crates.io/crates/event-listener/5.4.2) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [event-listener-strategy-0.5.4](https://crates.io/crates/event-listener-strategy/0.5.4) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [fastrand-2.5.0](https://crates.io/crates/fastrand/2.5.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [fdeflate-0.3.7](https://crates.io/crates/fdeflate/0.3.7) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/0d542e0c8804e39a.txt) · [LICENSE-MIT](licenses/c77a4cf9da729987.txt) |
| [find-msvc-tools-0.1.19](https://crates.io/crates/find-msvc-tools/0.1.19) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/378f5840b258e277.txt) |
| [flate2-1.2.0](https://crates.io/crates/flate2/1.2.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/025436edff4cfcdd.txt) |
| [foldhash-0.2.0](https://crates.io/crates/foldhash/0.2.0) | macOS, Windows, Linux | Zlib | [LICENSE](licenses/b1181a40b2a7b25c.txt) |
| [font-types-0.12.7](https://crates.io/crates/font-types/0.12.7) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/eba684204073ed71.txt) · [LICENSE-MIT](licenses/7b4c9a3946dfcea7.txt) |
| [fontconfig-0.11.0](https://crates.io/crates/fontconfig/0.11.0) | Linux | MIT | [LICENSE](licenses/2ae0635fa25509f3.txt) |
| [foreign-types-0.5.0](https://crates.io/crates/foreign-types/0.5.0) | macOS | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/c6596eb7be8581c1.txt) · [LICENSE-MIT](licenses/333ea3aaa3cadb81.txt) |
| [foreign-types-macros-0.2.4](https://crates.io/crates/foreign-types-macros/0.2.4) | macOS | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/c6596eb7be8581c1.txt) · [LICENSE-MIT](licenses/333ea3aaa3cadb81.txt) |
| [foreign-types-shared-0.3.1](https://crates.io/crates/foreign-types-shared/0.3.1) | macOS | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/c6596eb7be8581c1.txt) · [LICENSE-MIT](licenses/333ea3aaa3cadb81.txt) |
| [form_urlencoded-1.2.3](https://crates.io/crates/form_urlencoded/1.2.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/20c7855c364d57ea.txt) |
| [futures-core-0.3.34](https://crates.io/crates/futures-core/0.3.34) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/275c491d6d116055.txt) · [LICENSE-MIT](licenses/6652c868f35dfe5e.txt) |
| [futures-io-0.3.34](https://crates.io/crates/futures-io/0.3.34) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/275c491d6d116055.txt) · [LICENSE-MIT](licenses/6652c868f35dfe5e.txt) |
| [futures-lite-2.7.0](https://crates.io/crates/futures-lite/2.7.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) · [LICENSE-THIRD-PARTY](licenses/6226d0632e2e1a80.txt) |
| [futures-macro-0.3.34](https://crates.io/crates/futures-macro/0.3.34) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/275c491d6d116055.txt) · [LICENSE-MIT](licenses/6652c868f35dfe5e.txt) |
| [futures-task-0.3.34](https://crates.io/crates/futures-task/0.3.34) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/275c491d6d116055.txt) · [LICENSE-MIT](licenses/6652c868f35dfe5e.txt) |
| [futures-util-0.3.34](https://crates.io/crates/futures-util/0.3.34) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/275c491d6d116055.txt) · [LICENSE-MIT](licenses/6652c868f35dfe5e.txt) |
| [gethostname-1.1.0](https://crates.io/crates/gethostname/1.1.0) | Linux | Apache-2.0 | [LICENSE](licenses/a60eea8175145316.txt) |
| [getrandom-0.4.4](https://crates.io/crates/getrandom/0.4.4) | Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/aaff376532ea30a0.txt) · [LICENSE-MIT](licenses/523a42c25d245dde.txt) |
| [global-hotkey-0.11.0](https://crates.io/crates/global-hotkey/0.11.0) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/2ab5537b8c0cb1d4.txt) · [LICENSE.spdx](licenses/3b3a242fa1704327.txt) |
| [half-2.7.1](https://crates.io/crates/half/2.7.1) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a6cba85bc92e0cff.txt) · [LICENSE-MIT](licenses/508a77d2e7b51d98.txt) |
| [harfrust-0.16.2](https://crates.io/crates/harfrust/0.16.2) | macOS, Windows, Linux | MIT | [LICENSE](licenses/3a7c3f0b887abb7c.txt) · [LICENSE-UNICODE](licenses/e7a93b009565cfce.txt) |
| [hashbrown-0.14.5](https://crates.io/crates/hashbrown/0.14.5) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/ff8f68cb076caf8c.txt) |
| [hashbrown-0.17.2](https://crates.io/crates/hashbrown/0.17.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/ff8f68cb076caf8c.txt) |
| [hex-0.4.3](https://crates.io/crates/hex/0.4.3) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/c6596eb7be8581c1.txt) · [LICENSE-MIT](licenses/f7bdb3426d045cd5.txt) |
| [hybrid-array-0.4.16](https://crates.io/crates/hybrid-array/0.4.16) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a9040321c3712d8f.txt) · [LICENSE-MIT](licenses/70c9d40f1f9545c3.txt) |
| [iana-time-zone-0.1.65](https://crates.io/crates/iana-time-zone/0.1.65) | macOS, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/696759d65dfe558f.txt) · [LICENSE-MIT](licenses/da28ccc6b158fc2d.txt) |
| [icu_collections-2.4.0](https://crates.io/crates/icu_collections/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_locale_core-2.4.0](https://crates.io/crates/icu_locale_core/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_locale_fallback-2.4.0](https://crates.io/crates/icu_locale_fallback/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_locale_fallback_data-2.4.0](https://crates.io/crates/icu_locale_fallback_data/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_normalizer-2.4.0](https://crates.io/crates/icu_normalizer/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_normalizer_data-2.4.0](https://crates.io/crates/icu_normalizer_data/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_properties-2.4.0](https://crates.io/crates/icu_properties/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_properties_data-2.4.0](https://crates.io/crates/icu_properties_data/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_provider-2.4.0](https://crates.io/crates/icu_provider/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_segmenter-2.4.0](https://crates.io/crates/icu_segmenter/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [icu_segmenter_data-2.4.0](https://crates.io/crates/icu_segmenter_data/2.4.0) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [idna-1.1.0](https://crates.io/crates/idna/1.1.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/b38f11f6096706e6.txt) |
| [idna_adapter-1.2.2](https://crates.io/crates/idna_adapter/1.2.2) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/8b43ce8accd61e9d.txt) |
| [image-0.25.10](https://crates.io/crates/image/0.25.10) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/0d542e0c8804e39a.txt) · [LICENSE-MIT](licenses/c77a4cf9da729987.txt) |
| [imgref-1.12.3](https://crates.io/crates/imgref/1.12.3) | macOS, Windows, Linux | CC0-1.0 OR Apache-2.0 | [LICENSE-APACHE](licenses/c71d239df91726fc.txt) · [LICENSE-CC0](licenses/a2010f343487d3f7.txt) |
| [indexmap-2.15.0](https://crates.io/crates/indexmap/2.15.0) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/ecc269ef87fd38a1.txt) |
| [itoa-1.0.19](https://crates.io/crates/itoa/1.0.19) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [jobserver-0.1.36](https://crates.io/crates/jobserver/0.1.36) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/378f5840b258e277.txt) |
| [keyboard-types-0.8.3](https://crates.io/crates/keyboard-types/0.8.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/769f80b5bcb42ed0.txt) · [LICENSE-MIT](licenses/31dbbab009f1b2e5.txt) |
| [libc-0.2.192](https://crates.io/crates/libc/0.2.192) | macOS, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/123a331b5dbf04c3.txt) |
| [libloading-0.8.9](https://crates.io/crates/libloading/0.8.9) | Linux | ISC | [LICENSE](licenses/b29f8b01452350c2.txt) |
| [libm-0.2.16](https://crates.io/crates/libm/0.2.16) | macOS, Windows, Linux | MIT | [LICENSE.txt](licenses/3823dda7cf046602.txt) |
| [libyaml-rs-0.3.0](https://crates.io/crates/libyaml-rs/0.3.0) | macOS, Windows, Linux | MIT | [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [linear-srgb-0.6.15](https://crates.io/crates/linear-srgb/0.6.15) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/fbecdbfa83ee2dd8.txt) · [LICENSE-MIT](licenses/67aaaa760dad480d.txt) · [NOTICE](licenses/9721ceff2b18ef8f.txt) |
| [linux-raw-sys-0.12.1](https://crates.io/crates/linux-raw-sys/0.12.1) | Linux | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](licenses/3290ae0fbc9ddb77.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-Apache-2.0_WITH_LLVM-exception](licenses/268872b9816f90fd.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [linux-raw-sys-0.4.15](https://crates.io/crates/linux-raw-sys/0.4.15) | Linux | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](licenses/3290ae0fbc9ddb77.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-Apache-2.0_WITH_LLVM-exception](licenses/268872b9816f90fd.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [litemap-0.8.3](https://crates.io/crates/litemap/0.8.3) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [log-0.4.35](https://crates.io/crates/log/0.4.35) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [magemath-0.1.1](https://crates.io/crates/magemath/0.1.1) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/53ea932a868f6b0e.txt) · [LICENSE-ARM](licenses/650afbf29f214451.txt) · [LICENSE-MIT](licenses/ea17bff5189bc1a3.txt) |
| [magetypes-0.9.33](https://crates.io/crates/magetypes/0.9.33) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/53ea932a868f6b0e.txt) · [LICENSE-MIT](licenses/ea17bff5189bc1a3.txt) |
| [memchr-2.8.4](https://crates.io/crates/memchr/2.8.4) | macOS, Windows, Linux | Unlicense OR MIT | [COPYING](licenses/01c266bced4a434d.txt) · [LICENSE-MIT](licenses/0f96a83840e146e4.txt) · [UNLICENSE](licenses/7e12e5df4bae12cb.txt) |
| [memmap2-0.9.12](https://crates.io/crates/memmap2/0.9.12) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/04ea4849dba9dcae.txt) · [LICENSE-MIT](licenses/0d25d03b5ab49576.txt) |
| [miniz_oxide-0.8.9](https://crates.io/crates/miniz_oxide/0.8.9) | macOS, Windows, Linux | MIT OR Zlib OR Apache-2.0 | [LICENSE](licenses/4108245a1f2df9d4.txt) · [LICENSE-APACHE.md](licenses/0d542e0c8804e39a.txt) · [LICENSE-MIT.md](licenses/799e9ca9d179295e.txt) · [LICENSE-ZLIB.md](licenses/0a54e647fe541046.txt) |
| [miniz_oxide-0.9.1](https://crates.io/crates/miniz_oxide/0.9.1) | macOS, Windows, Linux | MIT OR Zlib OR Apache-2.0 | [LICENSE](licenses/4108245a1f2df9d4.txt) · [LICENSE-APACHE.md](licenses/0d542e0c8804e39a.txt) · [LICENSE-MIT.md](licenses/799e9ca9d179295e.txt) · [LICENSE-ZLIB.md](licenses/0a54e647fe541046.txt) |
| [moxcms-0.8.2](https://crates.io/crates/moxcms/0.8.2) | macOS, Windows, Linux | BSD-3-Clause OR Apache-2.0 | [LICENSE-APACHE.md](licenses/90bf2d659c430451.txt) · [LICENSE.md](licenses/2aa92cada6431e75.txt) |
| [moxcms-0.9.3](https://crates.io/crates/moxcms/0.9.3) | macOS, Windows, Linux | BSD-3-Clause OR Apache-2.0 | [LICENSE-APACHE.md](licenses/90bf2d659c430451.txt) · [LICENSE.md](licenses/2aa92cada6431e75.txt) |
| [muda-0.22.3](https://crates.io/crates/muda/0.22.3) | macOS, Windows | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/2ab5537b8c0cb1d4.txt) · [LICENSE.spdx](licenses/b99f9d43803f2ac9.txt) |
| [multiversion_no_op-1.0.0](https://crates.io/crates/multiversion_no_op/1.0.0) | macOS, Windows, Linux | Apache-2.0 OR MIT | [COPYRIGHT](licenses/d2a809eafabba137.txt) · [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/3fa4ca83dcc92378.txt) |
| [num-0.4.3](https://crates.io/crates/num/0.4.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [num-bigint-0.4.8](https://crates.io/crates/num-bigint/0.4.8) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [num-complex-0.4.6](https://crates.io/crates/num-complex/0.4.6) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [num-integer-0.1.47](https://crates.io/crates/num-integer/0.1.47) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [num-iter-0.1.46](https://crates.io/crates/num-iter/0.1.46) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [num-rational-0.4.2](https://crates.io/crates/num-rational/0.4.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [num-traits-0.2.19](https://crates.io/crates/num-traits/0.2.19) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [num_cpus-1.17.0](https://crates.io/crates/num_cpus/1.17.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/391a5396cec6230b.txt) |
| [objc-sys-0.3.5](https://crates.io/crates/objc-sys/0.3.5) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-0.5.3](https://crates.io/crates/objc2/0.5.3) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-0.6.5](https://crates.io/crates/objc2/0.6.5) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-app-kit-0.2.2](https://crates.io/crates/objc2-app-kit/0.2.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-app-kit-0.3.2](https://crates.io/crates/objc2-app-kit/0.3.2) | macOS | Zlib OR Apache-2.0 OR MIT | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/objc2-app-kit/0.3.2/source/Cargo.toml) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-core-data-0.2.2](https://crates.io/crates/objc2-core-data/0.2.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-core-foundation-0.3.2](https://crates.io/crates/objc2-core-foundation/0.3.2) | macOS | Zlib OR Apache-2.0 OR MIT | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/objc2-core-foundation/0.3.2/source/Cargo.toml) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-core-graphics-0.3.2](https://crates.io/crates/objc2-core-graphics/0.3.2) | macOS | Zlib OR Apache-2.0 OR MIT | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/objc2-core-graphics/0.3.2/source/Cargo.toml) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-core-image-0.2.2](https://crates.io/crates/objc2-core-image/0.2.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-core-text-0.3.2](https://crates.io/crates/objc2-core-text/0.3.2) | macOS | Zlib OR Apache-2.0 OR MIT | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/objc2-core-text/0.3.2/source/Cargo.toml) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-encode-4.1.0](https://crates.io/crates/objc2-encode/4.1.0) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-foundation-0.2.2](https://crates.io/crates/objc2-foundation/0.2.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-foundation-0.3.2](https://crates.io/crates/objc2-foundation/0.3.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-io-surface-0.3.2](https://crates.io/crates/objc2-io-surface/0.3.2) | macOS | Zlib OR Apache-2.0 OR MIT | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/objc2-io-surface/0.3.2/source/Cargo.toml) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-metal-0.2.2](https://crates.io/crates/objc2-metal/0.2.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-quartz-core-0.2.2](https://crates.io/crates/objc2-quartz-core/0.2.2) | macOS | MIT | [MIT](licenses/objc2-MIT.txt) · [basis](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) · [workspace](licenses/objc2-LICENSE.md) |
| [objc2-quartz-core-0.3.2](https://crates.io/crates/objc2-quartz-core/0.3.2) | macOS | Zlib OR Apache-2.0 OR MIT | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/objc2-quartz-core/0.3.2/source/Cargo.toml) · [workspace](licenses/objc2-LICENSE.md) |
| [once_cell-1.21.4](https://crates.io/crates/once_cell/1.21.4) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [ordered-stream-0.2.1](https://crates.io/crates/ordered-stream/0.2.1) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [owned_ttf_parser-0.25.3](https://crates.io/crates/owned_ttf_parser/0.25.3) | Linux | Apache-2.0 | [LICENSE](licenses/a6cba85bc92e0cff.txt) |
| [parking-2.2.1](https://crates.io/crates/parking/2.2.1) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) · [LICENSE-THIRD-PARTY](licenses/9a6d7a3c1b8edcc7.txt) |
| [percent-encoding-2.3.2](https://crates.io/crates/percent-encoding/2.3.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/b38f11f6096706e6.txt) |
| [phf-0.14.0](https://crates.io/crates/phf/0.14.0) | Linux | MIT | [LICENSE](licenses/0ab4d106b6faac07.txt) |
| [phf_generator-0.14.0](https://crates.io/crates/phf_generator/0.14.0) | Linux | MIT | [LICENSE](licenses/0ab4d106b6faac07.txt) |
| [phf_macros-0.14.0](https://crates.io/crates/phf_macros/0.14.0) | Linux | MIT | [LICENSE](licenses/0ab4d106b6faac07.txt) |
| [phf_shared-0.14.0](https://crates.io/crates/phf_shared/0.14.0) | Linux | MIT | [LICENSE](licenses/0ab4d106b6faac07.txt) |
| [pin-project-lite-0.2.19](https://crates.io/crates/pin-project-lite/0.2.19) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/0d542e0c8804e39a.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [piper-0.2.5](https://crates.io/crates/piper/0.2.5) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [pkg-config-0.3.34](https://crates.io/crates/pkg-config/0.3.34) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/378f5840b258e277.txt) |
| [png-0.18.1](https://crates.io/crates/png/0.18.1) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/eaf40297c75da471.txt) |
| [polling-3.12.0](https://crates.io/crates/polling/3.12.0) | Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [potential_utf-0.1.6](https://crates.io/crates/potential_utf/0.1.6) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [proc-macro-crate-3.5.0](https://crates.io/crates/proc-macro-crate/3.5.0) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/8ada45cd9f843acf.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [proc-macro2-1.0.113](https://crates.io/crates/proc-macro2/1.0.113) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [pxfm-0.2.5](https://crates.io/crates/pxfm/0.2.5) | macOS, Windows, Linux | BSD-3-Clause OR Apache-2.0 | [LICENSE-APACHE.md](licenses/90bf2d659c430451.txt) · [LICENSE.md](licenses/2aa92cada6431e75.txt) |
| [quick-xml-0.41.0](https://crates.io/crates/quick-xml/0.41.0) | Linux | MIT | [LICENSE-MIT.md](licenses/5b2c207dcf571267.txt) |
| [quote-1.0.47](https://crates.io/crates/quote/1.0.47) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [raw-window-handle-0.6.2](https://crates.io/crates/raw-window-handle/0.6.2) | macOS, Windows, Linux | MIT OR Apache-2.0 OR Zlib | [LICENSE-APACHE.md](licenses/0d542e0c8804e39a.txt) · [LICENSE-MIT.md](licenses/9c5a80639a57c1c9.txt) · [LICENSE-ZLIB.md](licenses/ae895c8576e682f3.txt) |
| [rayon-1.12.0](https://crates.io/crates/rayon/1.12.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/0621878e61f0d0fd.txt) |
| [rayon-core-1.13.0](https://crates.io/crates/rayon-core/1.13.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/0621878e61f0d0fd.txt) |
| [read-fonts-0.47.0](https://crates.io/crates/read-fonts/0.47.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/eba684204073ed71.txt) · [LICENSE-MIT](licenses/7b4c9a3946dfcea7.txt) |
| [regex-1.13.2](https://crates.io/crates/regex/1.13.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [regex-automata-0.4.19](https://crates.io/crates/regex-automata/0.4.19) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [regex-syntax-0.8.12](https://crates.io/crates/regex-syntax/0.8.12) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/6485b8ed310d3f03.txt) |
| [rgb-0.8.53](https://crates.io/crates/rgb/0.8.53) | macOS, Windows, Linux | MIT | [LICENSE](licenses/457b464bc0fba8a3.txt) |
| [rten-0.28.0](https://crates.io/crates/rten/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten/0.28.0/source/Cargo.toml) |
| [rten-base-0.28.0](https://crates.io/crates/rten-base/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-base/0.28.0/source/Cargo.toml) |
| [rten-gemm-0.28.0](https://crates.io/crates/rten-gemm/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-gemm/0.28.0/source/Cargo.toml) |
| [rten-imageproc-0.28.0](https://crates.io/crates/rten-imageproc/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-imageproc/0.28.0/source/Cargo.toml) |
| [rten-onnx-0.28.0](https://crates.io/crates/rten-onnx/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-onnx/0.28.0/source/Cargo.toml) |
| [rten-parallel-0.28.0](https://crates.io/crates/rten-parallel/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-parallel/0.28.0/source/Cargo.toml) |
| [rten-shape-inference-0.28.0](https://crates.io/crates/rten-shape-inference/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-shape-inference/0.28.0/source/Cargo.toml) |
| [rten-simd-0.28.0](https://crates.io/crates/rten-simd/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-simd/0.28.0/source/Cargo.toml) |
| [rten-tensor-0.28.0](https://crates.io/crates/rten-tensor/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-tensor/0.28.0/source/Cargo.toml) |
| [rten-vecmath-0.28.0](https://crates.io/crates/rten-vecmath/0.28.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/rten-vecmath/0.28.0/source/Cargo.toml) |
| [rustc-hash-2.1.5](https://crates.io/crates/rustc-hash/2.1.5) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/95bd3988beee069f.txt) · [LICENSE-MIT](licenses/30fefc3a7d6a0041.txt) |
| [rustix-0.38.44](https://crates.io/crates/rustix/0.38.44) | Linux | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](licenses/377c2e7c53250cc5.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-Apache-2.0_WITH_LLVM-exception](licenses/268872b9816f90fd.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [rustix-1.1.7](https://crates.io/crates/rustix/1.1.7) | Linux | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](licenses/377c2e7c53250cc5.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-Apache-2.0_WITH_LLVM-exception](licenses/268872b9816f90fd.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [rustversion-1.0.23](https://crates.io/crates/rustversion/1.0.23) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [rxing-0.9.4](https://crates.io/crates/rxing/0.9.4) | macOS, Windows, Linux | Apache-2.0 | [LICENSE](licenses/865b180617725f20.txt) |
| [rxing-one-d-proc-derive-0.9.2](https://crates.io/crates/rxing-one-d-proc-derive/0.9.2) | macOS, Windows, Linux | Apache-2.0 | [LICENSE](licenses/c71d239df91726fc.txt) |
| [ryu-1.0.24](https://crates.io/crates/ryu/1.0.24) | macOS, Windows, Linux | Apache-2.0 OR BSL-1.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-BOOST](licenses/c9bff75738922193.txt) |
| [safe_unaligned_simd-0.2.5](https://crates.io/crates/safe_unaligned_simd/0.2.5) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/bb7853cac6440946.txt) · [LICENSE-MIT](licenses/78447eae13c9a558.txt) |
| [scoped-tls-1.0.1](https://crates.io/crates/scoped-tls/1.0.1) | Linux | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/378f5840b258e277.txt) |
| [scopeguard-1.2.0](https://crates.io/crates/scopeguard/1.2.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/fb77f0a9c53e473a.txt) |
| [sctk-adwaita-0.10.1](https://crates.io/crates/sctk-adwaita/0.10.1) | Linux | MIT | [LICENSE](licenses/65fc947f4bac882a.txt) |
| [semver-1.0.28](https://crates.io/crates/semver/1.0.28) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [serde-1.0.230](https://crates.io/crates/serde/1.0.230) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [serde_core-1.0.230](https://crates.io/crates/serde_core/1.0.230) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [serde_derive-1.0.230](https://crates.io/crates/serde_derive/1.0.230) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [serde_json-1.0.158](https://crates.io/crates/serde_json/1.0.158) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [serde_repr-0.1.21](https://crates.io/crates/serde_repr/0.1.21) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [serde_spanned-1.1.3](https://crates.io/crates/serde_spanned/1.1.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/249fdb6694467dd6.txt) · [LICENSE-MIT](licenses/6efb0476a1cc0850.txt) |
| [sha2-0.11.3](https://crates.io/crates/sha2/0.11.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a9040321c3712d8f.txt) · [LICENSE-MIT](licenses/831e0f43ad0bf014.txt) |
| [shlex-2.0.1](https://crates.io/crates/shlex/2.0.1) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/553fffcd9b1cb158.txt) · [LICENSE-MIT](licenses/4455bf75a9115410.txt) |
| [signal-hook-registry-1.4.9](https://crates.io/crates/signal-hook-registry/1.4.9) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/503558bfefe66ca1.txt) |
| [simd-adler32-0.3.10](https://crates.io/crates/simd-adler32/0.3.10) | macOS, Windows, Linux | MIT | [LICENSE.md](licenses/42a35170233e83e1.txt) |
| [simdutf8-0.1.5](https://crates.io/crates/simdutf8/0.1.5) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-Apache](licenses/0cec06e0e55fbc3d.txt) · [LICENSE-MIT](licenses/1847e0e0698142ed.txt) |
| [siphasher-1.0.6](https://crates.io/crates/siphasher/1.0.6) | Linux | MIT OR Apache-2.0 | [COPYING](licenses/c962ee4d1d05ddc1.txt) · [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/f9c4c77baa382800.txt) |
| [sirocco-0.4.3](https://crates.io/crates/sirocco/0.4.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/c6596eb7be8581c1.txt) · [LICENSE-MIT](licenses/b3186a91d30027fb.txt) |
| [skrifa-0.50.0](https://crates.io/crates/skrifa/0.50.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/eba684204073ed71.txt) · [LICENSE-MIT](licenses/7b4c9a3946dfcea7.txt) |
| [slab-0.4.12](https://crates.io/crates/slab/0.4.12) | Linux | MIT | [LICENSE](licenses/8ce0830173fdac60.txt) |
| [smallvec-1.16.8](https://crates.io/crates/smallvec/1.16.8) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/0b28172679e0009b.txt) |
| [smithay-client-toolkit-0.19.2](https://crates.io/crates/smithay-client-toolkit/0.19.2) | Linux | MIT | [LICENSE.txt](licenses/13c0147abe1c7607.txt) |
| [smol_str-0.2.2](https://crates.io/crates/smol_str/0.2.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [softbuffer-0.4.8](https://crates.io/crates/softbuffer/0.4.8) | Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a4445427440043e8.txt) · [LICENSE-MIT](licenses/0463bfa47d6d763d.txt) |
| [stable_deref_trait-1.2.1](https://crates.io/crates/stable_deref_trait/1.2.1) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/5e05b024f653a5ce.txt) |
| [static_assertions-1.1.0](https://crates.io/crates/static_assertions/1.1.0) | Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/ea084a2373ebc1f0.txt) |
| [strict-num-0.1.1](https://crates.io/crates/strict-num/0.1.1) | Linux | MIT | [LICENSE](licenses/3085885678bb161f.txt) |
| [syn-2.0.119](https://crates.io/crates/syn/2.0.119) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [syn-3.0.15](https://crates.io/crates/syn/3.0.15) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [synstructure-0.14.0](https://crates.io/crates/synstructure/0.14.0) | macOS, Windows, Linux | MIT | [LICENSE](licenses/219920e865eee70b.txt) |
| [sys-locale-0.3.2](https://crates.io/crates/sys-locale/0.3.2) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/c71d239df91726fc.txt) · [LICENSE-MIT](licenses/5cc390ab5e5e6507.txt) |
| [thiserror-1.0.69](https://crates.io/crates/thiserror/1.0.69) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [thiserror-2.0.32](https://crates.io/crates/thiserror/2.0.32) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [thiserror-impl-1.0.69](https://crates.io/crates/thiserror-impl/1.0.69) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [thiserror-impl-2.0.32](https://crates.io/crates/thiserror-impl/2.0.32) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [tiny-keccak-2.0.2](https://crates.io/crates/tiny-keccak/2.0.2) | Linux | CC0-1.0 | [LICENSE](licenses/a2010f343487d3f7.txt) |
| [tiny-skia-0.11.4](https://crates.io/crates/tiny-skia/0.11.4) | Linux | BSD-3-Clause | [LICENSE](licenses/6d41e05f1d54fe72.txt) |
| [tiny-skia-path-0.11.4](https://crates.io/crates/tiny-skia-path/0.11.4) | Linux | BSD-3-Clause | [LICENSE](licenses/6d41e05f1d54fe72.txt) |
| [tiny-xlib-0.2.5](https://crates.io/crates/tiny-xlib/0.2.5) | Linux | MIT OR Apache-2.0 OR Zlib | [LICENSE-APACHE.md](licenses/0d542e0c8804e39a.txt) · [LICENSE-MIT.md](licenses/62be8c740f627b00.txt) · [LICENSE-ZLIB.md](licenses/03aa2a4f2faa5679.txt) |
| [tinystr-0.8.5](https://crates.io/crates/tinystr/0.8.5) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [toml-1.2.3+spec-1.1.0](https://crates.io/crates/toml/1.2.3+spec-1.1.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/249fdb6694467dd6.txt) · [LICENSE-MIT](licenses/6efb0476a1cc0850.txt) |
| [toml_datetime-1.1.3+spec-1.1.0](https://crates.io/crates/toml_datetime/1.1.3+spec-1.1.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/249fdb6694467dd6.txt) · [LICENSE-MIT](licenses/6efb0476a1cc0850.txt) |
| [toml_edit-0.25.22+spec-1.1.0](https://crates.io/crates/toml_edit/0.25.22+spec-1.1.0) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/249fdb6694467dd6.txt) · [LICENSE-MIT](licenses/6efb0476a1cc0850.txt) |
| [toml_parser-1.1.7+spec-1.1.0](https://crates.io/crates/toml_parser/1.1.7+spec-1.1.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/249fdb6694467dd6.txt) · [LICENSE-MIT](licenses/6efb0476a1cc0850.txt) |
| [toml_writer-1.2.0+spec-1.1.0](https://crates.io/crates/toml_writer/1.2.0+spec-1.1.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/249fdb6694467dd6.txt) · [LICENSE-MIT](licenses/6efb0476a1cc0850.txt) |
| [tracing-0.1.45](https://crates.io/crates/tracing/0.1.45) | macOS, Windows, Linux | MIT | [LICENSE](licenses/898b1ae9821e98da.txt) |
| [tracing-attributes-0.1.32](https://crates.io/crates/tracing-attributes/0.1.32) | macOS, Windows, Linux | MIT | [LICENSE](licenses/898b1ae9821e98da.txt) |
| [tracing-core-0.1.37](https://crates.io/crates/tracing-core/0.1.37) | macOS, Windows, Linux | MIT | [LICENSE](licenses/898b1ae9821e98da.txt) |
| [tray-icon-0.29.0](https://crates.io/crates/tray-icon/0.29.0) | macOS, Windows | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/2ab5537b8c0cb1d4.txt) · [LICENSE.spdx](licenses/6c1e5d0ccf5e8951.txt) |
| [ttf-parser-0.25.1](https://crates.io/crates/ttf-parser/0.25.1) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/f3c9fe731c701ed7.txt) |
| [typeid-1.0.3](https://crates.io/crates/typeid/1.0.3) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [typenum-1.20.1](https://crates.io/crates/typenum/1.20.1) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE](licenses/db11fec9946737df.txt) · [LICENSE-APACHE](licenses/516b24e051bf5630.txt) · [LICENSE-MIT](licenses/a825bd853ab71619.txt) |
| [ultrahdr-core-0.4.1](https://crates.io/crates/ultrahdr-core/0.4.1) | macOS, Windows, Linux | Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/ultrahdr-core/0.4.1/source/Cargo.toml) |
| [ultrahdr-rs-0.3.5](https://crates.io/crates/ultrahdr-rs/0.3.5) | macOS, Windows, Linux | Apache-2.0 | [Apache-2.0](licenses/reference-Apache-2.0.txt) · [basis](https://docs.rs/crate/ultrahdr-rs/0.3.5/source/Cargo.toml) |
| [unicode-bidi-0.3.18](https://crates.io/crates/unicode-bidi/0.3.18) | macOS, Windows, Linux | MIT OR Apache-2.0 | [COPYRIGHT](licenses/edb20b474f6cbd4f.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/7b63ecd5f1902af1.txt) |
| [unicode-ident-1.0.27](https://crates.io/crates/unicode-ident/1.0.27) | macOS, Windows, Linux | (MIT OR Apache-2.0) AND Unicode-3.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) · [LICENSE-UNICODE](licenses/f7db81051789b729.txt) |
| [unicode-properties-0.1.5](https://crates.io/crates/unicode-properties/0.1.5) | macOS, Windows, Linux | (MIT OR Apache-2.0) AND Unicode-3.0 | [COPYRIGHT](licenses/23860c2a7b5d96b2.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/7b63ecd5f1902af1.txt) · [LICENSE-UNICODE](licenses/e7a93b009565cfce.txt) |
| [unicode-segmentation-1.14.0](https://crates.io/crates/unicode-segmentation/1.14.0) | macOS, Windows, Linux | MIT OR Apache-2.0 | [COPYRIGHT](licenses/23860c2a7b5d96b2.txt) · [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/7b63ecd5f1902af1.txt) |
| [url-2.5.9](https://crates.io/crates/url/2.5.9) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/b38f11f6096706e6.txt) |
| [utf8_iter-1.1.0](https://crates.io/crates/utf8_iter/1.1.0) | macOS, Windows, Linux | Apache-2.0 OR MIT | [COPYRIGHT](licenses/c30152c94a6d75e0.txt) · [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/3fa4ca83dcc92378.txt) |
| [utf_types-1.0.0](https://crates.io/crates/utf_types/1.0.0) | macOS, Windows, Linux | Apache-2.0 OR MIT | [COPYRIGHT](licenses/3210be7332b5bdf4.txt) · [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/3fa4ca83dcc92378.txt) |
| [uuid-1.30.1](https://crates.io/crates/uuid/1.30.1) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/436bc5a105d8e57d.txt) |
| [version_check-0.9.5](https://crates.io/crates/version_check/0.9.5) | Linux | MIT/Apache-2.0 | [LICENSE-APACHE](licenses/a60eea8175145316.txt) · [LICENSE-MIT](licenses/b7e650f3fce5c532.txt) |
| [wayland-backend-0.3.17](https://crates.io/crates/wayland-backend/0.3.17) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wayland-client-0.31.15](https://crates.io/crates/wayland-client/0.31.15) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wayland-csd-frame-0.3.0](https://crates.io/crates/wayland-csd-frame/0.3.0) | Linux | MIT | [LICENSE](licenses/c138726a726ac37b.txt) |
| [wayland-cursor-0.31.14](https://crates.io/crates/wayland-cursor/0.31.14) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wayland-protocols-0.32.13](https://crates.io/crates/wayland-protocols/0.32.13) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wayland-protocols-plasma-0.3.12](https://crates.io/crates/wayland-protocols-plasma/0.3.12) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wayland-protocols-wlr-0.3.12](https://crates.io/crates/wayland-protocols-wlr/0.3.12) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wayland-scanner-0.31.11](https://crates.io/crates/wayland-scanner/0.31.11) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wayland-sys-0.31.11](https://crates.io/crates/wayland-sys/0.31.11) | Linux | MIT | [LICENSE.txt](licenses/1cb6f4dee8c649f1.txt) |
| [wide-1.8.0](https://crates.io/crates/wide/1.8.0) | macOS, Windows, Linux | Zlib OR Apache-2.0 OR MIT | [LICENSE-APACHE.txt](licenses/d64ac6ba60c73521.txt) · [LICENSE-MIT.txt](licenses/69c62cda6938d510.txt) · [LICENSE-ZLIB.txt](licenses/3c6921f3dfec0bed.txt) |
| [windows-0.101.0](https://crates.io/crates/windows/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-0.62.2](https://crates.io/crates/windows/0.62.2) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-collections-0.101.0](https://crates.io/crates/windows-collections/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-collections-0.3.2](https://crates.io/crates/windows-collections/0.3.2) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-core-0.101.0](https://crates.io/crates/windows-core/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-core-0.62.2](https://crates.io/crates/windows-core/0.62.2) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-future-0.101.0](https://crates.io/crates/windows-future/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-future-0.3.2](https://crates.io/crates/windows-future/0.3.2) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-implement-0.101.0](https://crates.io/crates/windows-implement/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-implement-0.60.2](https://crates.io/crates/windows-implement/0.60.2) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-interface-0.101.0](https://crates.io/crates/windows-interface/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-interface-0.59.3](https://crates.io/crates/windows-interface/0.59.3) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-link-0.101.0](https://crates.io/crates/windows-link/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-link-0.2.1](https://crates.io/crates/windows-link/0.2.1) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-numerics-0.101.0](https://crates.io/crates/windows-numerics/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-numerics-0.3.1](https://crates.io/crates/windows-numerics/0.3.1) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-reference-0.101.0](https://crates.io/crates/windows-reference/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-result-0.101.0](https://crates.io/crates/windows-result/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-result-0.4.1](https://crates.io/crates/windows-result/0.4.1) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-strings-0.101.0](https://crates.io/crates/windows-strings/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-strings-0.5.1](https://crates.io/crates/windows-strings/0.5.1) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-sys-0.52.0](https://crates.io/crates/windows-sys/0.52.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-sys-0.59.0](https://crates.io/crates/windows-sys/0.59.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-sys-0.61.2](https://crates.io/crates/windows-sys/0.61.2) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-targets-0.52.6](https://crates.io/crates/windows-targets/0.52.6) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-threading-0.101.0](https://crates.io/crates/windows-threading/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-threading-0.2.1](https://crates.io/crates/windows-threading/0.2.1) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows-time-0.101.0](https://crates.io/crates/windows-time/0.101.0) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [windows_x86_64_msvc-0.52.6](https://crates.io/crates/windows_x86_64_msvc/0.52.6) | Windows | MIT OR Apache-2.0 | [license-apache-2.0](licenses/c16f8dcf1a368b83.txt) · [license-mit](licenses/c2cfccb812fe4821.txt) |
| [winit-0.30.13](https://crates.io/crates/winit/0.30.13) | macOS, Windows, Linux | Apache-2.0 | [LICENSE](licenses/6dc0e068dcf3a5bc.txt) |
| [winnow-1.0.5](https://crates.io/crates/winnow/1.0.5) | macOS, Windows, Linux | MIT | [LICENSE-MIT](licenses/cb5aedb296c5246d.txt) |
| [writeable-0.6.4](https://crates.io/crates/writeable/0.6.4) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [x11-dl-2.21.0](https://crates.io/crates/x11-dl/2.21.0) | Linux | MIT | [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [x11rb-0.13.2](https://crates.io/crates/x11rb/0.13.2) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/a72561f47c1f6655.txt) |
| [x11rb-protocol-0.13.2](https://crates.io/crates/x11rb-protocol/0.13.2) | Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/cfc7749b96f63bd3.txt) · [LICENSE-MIT](licenses/a72561f47c1f6655.txt) |
| [xcursor-0.3.12](https://crates.io/crates/xcursor/0.3.12) | Linux | MIT | [LICENSE](licenses/31dc8e96da19f1bb.txt) |
| [xim-ctext-0.3.0](https://crates.io/crates/xim-ctext/0.3.0) | Linux | MIT | [MIT](licenses/efa1224931b98468.txt) · [basis](https://github.com/Riey/xim-rs/blob/65f77e44524ba487285a63aac4080faf2c05b4ed/LICENSE) |
| [xim-parser-0.2.2](https://crates.io/crates/xim-parser/0.2.2) | Linux | MIT | [MIT](licenses/efa1224931b98468.txt) · [basis](https://github.com/Riey/xim-rs/blob/7300de35a111de2df1a694bf70454532a8419685/LICENSE) |
| [xkbcommon-dl-0.4.2](https://crates.io/crates/xkbcommon-dl/0.4.2) | Linux | MIT | [LICENSE](licenses/d1459611105ccc28.txt) |
| [xkeysym-0.2.1](https://crates.io/crates/xkeysym/0.2.1) | Linux | MIT OR Apache-2.0 OR Zlib | [LICENSE-APACHE](licenses/d4aca2f5936fa638.txt) · [LICENSE-MIT](licenses/875e64a5df9f892e.txt) · [LICENSE-ZLIB](licenses/319736510aa7dbd6.txt) |
| [yaml_serde-0.10.7](https://crates.io/crates/yaml_serde/0.10.7) | macOS, Windows, Linux | MIT OR Apache-2.0 | [LICENSE-APACHE](licenses/62c7a1e35f564068.txt) · [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [yeslogic-fontconfig-sys-6.0.2](https://crates.io/crates/yeslogic-fontconfig-sys/6.0.2) | Linux | MIT | [LICENSE](licenses/2ae0635fa25509f3.txt) |
| [yoke-0.8.4](https://crates.io/crates/yoke/0.8.4) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [yoke-derive-0.8.4](https://crates.io/crates/yoke-derive/0.8.4) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [zbus-5.19.3](https://crates.io/crates/zbus/5.19.3) | Linux | MIT | [LICENSE](licenses/260e4ff3fc493695.txt) |
| [zbus-lockstep-0.5.2](https://crates.io/crates/zbus-lockstep/0.5.2) | Linux | MIT | [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [zbus-lockstep-macros-0.5.2](https://crates.io/crates/zbus-lockstep-macros/0.5.2) | Linux | MIT | [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [zbus_macros-5.19.3](https://crates.io/crates/zbus_macros/5.19.3) | Linux | MIT | [LICENSE](licenses/260e4ff3fc493695.txt) |
| [zbus_names-4.3.5](https://crates.io/crates/zbus_names/4.3.5) | Linux | MIT | [LICENSE](licenses/260e4ff3fc493695.txt) |
| [zbus_xml-5.2.1](https://crates.io/crates/zbus_xml/5.2.1) | Linux | MIT | [LICENSE](licenses/260e4ff3fc493695.txt) |
| [zcheapstr-1.4.0](https://crates.io/crates/zcheapstr/1.4.0) | Linux | MIT | [LICENSE](licenses/59871bb1612f8a05.txt) |
| [zed-xim-0.4.0-zed](https://crates.io/crates/zed-xim/0.4.0-zed) | Linux | MIT | [LICENSE](licenses/efa1224931b98468.txt) |
| [zeno-0.3.3](https://crates.io/crates/zeno/0.3.3) | macOS, Windows, Linux | Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/7cfd738c53d61c79.txt) · [LICENSE-MIT](licenses/34dff8202d63e6df.txt) |
| [zerocopy-0.8.66](https://crates.io/crates/zerocopy/0.8.66) | macOS, Windows, Linux | BSD-2-Clause OR Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/9d185ac6703c4b04.txt) · [LICENSE-BSD](licenses/83c1763356e822ad.txt) · [LICENSE-MIT](licenses/1a2f5c12ddc934d5.txt) |
| [zerocopy-derive-0.8.66](https://crates.io/crates/zerocopy-derive/0.8.66) | macOS, Windows, Linux | BSD-2-Clause OR Apache-2.0 OR MIT | [LICENSE-APACHE](licenses/9d185ac6703c4b04.txt) · [LICENSE-BSD](licenses/83c1763356e822ad.txt) · [LICENSE-MIT](licenses/1a2f5c12ddc934d5.txt) |
| [zerofrom-0.1.8](https://crates.io/crates/zerofrom/0.1.8) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [zerofrom-derive-0.1.8](https://crates.io/crates/zerofrom-derive/0.1.8) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [zerotrie-0.2.5](https://crates.io/crates/zerotrie/0.2.5) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [zerovec-0.11.9](https://crates.io/crates/zerovec/0.11.9) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [zerovec-derive-0.11.7](https://crates.io/crates/zerovec-derive/0.11.7) | macOS, Windows, Linux | Unicode-3.0 | [LICENSE](licenses/f367c1b8e1aa2624.txt) |
| [zlib-rs-0.6.10](https://crates.io/crates/zlib-rs/0.6.10) | macOS, Windows, Linux | Zlib | [LICENSE](licenses/e72111c52b7d96eb.txt) |
| [zmij-1.0.23](https://crates.io/crates/zmij/1.0.23) | macOS, Windows, Linux | MIT | [LICENSE-MIT](licenses/23f18e03dc49df91.txt) |
| [zune-core-0.5.6](https://crates.io/crates/zune-core/0.5.6) | macOS, Windows, Linux | MIT OR Apache-2.0 OR Zlib | [LICENSE-APACHE](licenses/c71d239df91726fc.txt) · [LICENSE-MIT](licenses/d30047bca3b51663.txt) · [LICENSE-ZLIB](licenses/d201d14804d3bcd3.txt) |
| [zune-jpeg-0.5.19](https://crates.io/crates/zune-jpeg/0.5.19) | macOS, Windows, Linux | MIT OR Apache-2.0 OR Zlib | [LICENSE-APACHE](licenses/c71d239df91726fc.txt) · [LICENSE-MIT](licenses/d30047bca3b51663.txt) · [LICENSE-ZLIB](licenses/d201d14804d3bcd3.txt) |
| [zvariant-5.15.3](https://crates.io/crates/zvariant/5.15.3) | Linux | MIT | [LICENSE](licenses/260e4ff3fc493695.txt) |
| [zvariant_derive-5.15.1](https://crates.io/crates/zvariant_derive/5.15.1) | Linux | MIT | [LICENSE](licenses/260e4ff3fc493695.txt) |
| [zvariant_utils-4.2.2](https://crates.io/crates/zvariant_utils/4.2.2) | Linux | MIT | [LICENSE](licenses/23f18e03dc49df91.txt) |
