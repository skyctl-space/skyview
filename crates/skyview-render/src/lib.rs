pub mod cpu;
#[cfg(target_arch = "wasm32")]
pub mod gl;

/// The pinned label font, embedded in the binary (DejaVu Sans Mono, Bitstream Vera licence). Hosts load the same file as a web font.
pub const FONT_BYTES: &[u8] = include_bytes!("../assets/DejaVuSansMono.ttf");
