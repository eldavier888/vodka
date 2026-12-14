//! Lines for the console that cannot fail.
//!
//! The standard `println!` and `eprintln!` panic when the write fails: a
//! launcher that closed its end of the pipe, a log file on a full disk. Many
//! of our lines are said from hooks the title calls, which cannot unwind, so
//! that panic ended the game. Here a line that cannot be written is dropped.
//!
//! The crates that run beside the title define `println!` and `eprintln!` of
//! their own over these. Ported from larpcity/larp #2755 (e59310e2,
//! GPL-3.0-or-later).

use std::fmt::Arguments;
use std::io::Write;

fn line(to: &mut impl Write, text: Arguments<'_>) {
    let _ = to.write_fmt(format_args!("{text}\n"));
}

/// A line to the standard output, as `println!` writes it.
pub fn stdout(text: Arguments<'_>) {
    line(&mut std::io::stdout().lock(), text);
}

/// A line to the standard error, as `eprintln!` writes it.
pub fn stderr(text: Arguments<'_>) {
    line(&mut std::io::stderr().lock(), text);
}

#[cfg(test)]
mod tests {
    use super::line;
    use std::io::{Error, ErrorKind, Write};

    /// A pipe whose reader is gone.
    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(Error::new(ErrorKind::BrokenPipe, "the pipe is being closed"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(Error::new(ErrorKind::BrokenPipe, "the pipe is being closed"))
        }
    }

    #[test]
    fn a_line_that_cannot_be_written_is_dropped() {
        line(&mut Closed, format_args!("settings menu: {}", 1));
    }

    #[test]
    fn a_line_goes_out_whole_with_its_end() {
        let mut to = Vec::new();
        line(&mut to, format_args!("console        {}", "Series S"));
        assert_eq!(to, b"console        Series S\n");
    }
}
