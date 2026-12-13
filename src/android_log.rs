use std::{
    backtrace::Backtrace,
    ffi::{CStr, CString, c_char, c_int},
    io::{self, Write},
};

use tracing::{Level, Metadata};
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Copy)]
#[repr(i32)]
enum Priority {
    Verbose = 2,
    Debug = 3,
    Info = 4,
    Warn = 5,
    Error = 6,
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

fn log_lines(priority: Priority, tag: &CStr, message: &str) {
    for line in message.lines() {
        let Ok(line) = CString::new(line.replace('\0', "\\0")) else {
            continue;
        };
        unsafe {
            __android_log_write(priority as c_int, tag.as_ptr(), line.as_ptr());
        }
    }
}

pub(super) struct Logcat;

impl<'a> MakeWriter<'a> for Logcat {
    type Writer = LogcatWriter;

    fn make_writer(&'a self) -> Self::Writer {
        LogcatWriter::new(Priority::Info)
    }

    fn make_writer_for(&'a self, metadata: &Metadata<'_>) -> Self::Writer {
        let priority = match *metadata.level() {
            Level::TRACE => Priority::Verbose,
            Level::DEBUG => Priority::Debug,
            Level::INFO => Priority::Info,
            Level::WARN => Priority::Warn,
            Level::ERROR => Priority::Error,
        };
        LogcatWriter::new(priority)
    }
}

pub(super) struct LogcatWriter {
    priority: Priority,
    buffer: Vec<u8>,
}

impl LogcatWriter {
    fn new(priority: Priority) -> Self {
        Self {
            priority,
            buffer: Vec::new(),
        }
    }
}

impl Write for LogcatWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        log_lines(
            self.priority,
            c"Era",
            &String::from_utf8_lossy(&self.buffer),
        );
        self.buffer.clear();
        Ok(())
    }
}

impl Drop for LogcatWriter {
    fn drop(&mut self) {
        // The fmt layer drops each event's writer without flushing it.
        let _ = self.flush();
    }
}

pub(super) fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let backtrace = Backtrace::force_capture();
        // Logcat truncates long entries, so emit the backtrace one line at a time.
        log_lines(
            Priority::Error,
            c"EraPanic",
            &format!("{info}\n{backtrace}"),
        );
    }));
}
