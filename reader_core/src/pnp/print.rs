use super::bindings;

/// Legacy hint for fixed-width hosts. The Chinese overlay measures UTF-8 text in pixels.
pub fn set_print_max_len(max_len: u32) {
    unsafe { bindings::host_set_print_max_len(max_len) }
}

/// Highlight a run of ASCII digits on the last line, starting at a UTF-8 byte offset.
pub fn highlight_digits(start: usize, count: usize) {
    unsafe { bindings::host_highlight_digits(start as u32, count as u32) }
}

/// Print to the console screen.
/// Use of the macro is recommended instead of this.
pub fn println_impl(text: &str, color: u32) {
    unsafe { bindings::host_print(text.as_ptr() as u32, text.len() as u32, color) }
}

/// Prints to the console screen.
///
/// # Examples
/// ```
/// pnp::println!("Test: {:x}", 0xaabbccddu32);
/// ```
#[macro_export]
macro_rules! println_impl_macro {
    () => {
        $crate::pnp::println_impl("", 0xffffff)
    };
    (color = $color:expr, $($arg:tt)*) => {{
        $crate::pnp::println_impl(&alloc::format!($($arg)*), $color);
    }};
    ($($arg:tt)*) => {{
        $crate::pnp::println_impl(&alloc::format!($($arg)*), 0xffffff);
    }};

}

pub use println_impl_macro as println;
