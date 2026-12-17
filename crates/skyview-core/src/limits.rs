//! Size caps for everything the host hands in as text or bytes (documented in docs/api.md). The byte length is checked BEFORE the
//! text is parsed, so a hostile or mistaken input costs nothing; the counts inside are capped again by each parser.

/// The user objects (`set_user_objects`): 4 MiB.
pub const MAX_OBJECTS_JSON: usize = 4 << 20;
/// The observation list (`set_list`): 512 KiB.
pub const MAX_LIST_JSON: usize = 512 << 10;
/// Everything else the host sends as JSON (theme, layers, landscape, bodies, surveys, cardinals): 64 KiB.
pub const MAX_SMALL_JSON: usize = 64 << 10;
/// Most bodies (Sun, Moon, planets) and most surveys the host may set.
pub const MAX_BODIES: usize = 100;
pub const MAX_SURVEYS: usize = 16;
/// The text-width cache of the renderer is emptied when it holds this many entries.
pub const MAX_WIDTH_CACHE: usize = 4096;

/// `Err` naming the input when `s` is longer than `max` bytes.
pub fn check_len(what: &str, s: &str, max: usize) -> Result<(), String> {
    if s.len() > max {
        Err(format!("{what}: at most {max} bytes of JSON"))
    } else {
        Ok(())
    }
}

/// `Err` when any number is NaN or infinite: a setter that takes angles refuses it and keeps its state.
pub fn check_finite(what: &str, v: &[f64]) -> Result<(), String> {
    if v.iter().all(|x| x.is_finite()) {
        Ok(())
    } else {
        Err(format!("{what}: numbers must be finite"))
    }
}
