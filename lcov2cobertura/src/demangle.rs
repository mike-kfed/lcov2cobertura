//! Interface and implementation of different demanglers
use std::{
    borrow::Cow,
    io::{self, BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use regex::Regex;
use rustc_demangle::demangle;

/// Basic interface to demangle function/method names
pub trait Demangler<'a, 'b> {
    /// Demangle an identifier
    /// # Errors
    /// IO Errors
    fn demangle(&'b mut self, ident: &'a str) -> io::Result<Cow<'a, str>>;
    /// Consumes the instance closing opened resources
    /// # Errors
    /// IO Errors
    fn stop(self) -> io::Result<()>;
}

/// C++ demangling, actually accepts any demangler tool that works over standard input/standard output.
/// It writes the mangled named to spawned process' standard input and reads the demangled response from
/// standard output
pub struct CppDemangler {
    child: Child,
    child_in: ChildStdin,
    child_out: BufReader<ChildStdout>,
}

impl CppDemangler {
    /// Pass in full path to command that does the demangling.
    /// # Errors
    /// IO Errors
    /// # Panics
    /// unlikely
    #[allow(
        clippy::unwrap_used,
        clippy::unwrap_in_result,
        reason = "stdin/stdout is only taken once, panic unlikely"
    )]
    pub fn new(cmd: &str) -> io::Result<Self> {
        let mut child = Command::new(cmd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let child_in = child.stdin.take().unwrap();
        let child_out = BufReader::new(child.stdout.take().unwrap());
        Ok(Self {
            child,
            child_in,
            child_out,
        })
    }
}

impl<'a> Demangler<'a, '_> for CppDemangler {
    fn demangle(&mut self, ident: &str) -> io::Result<Cow<'a, str>> {
        self.child_in.write_all(format!("{ident}\n").as_bytes())?;
        let mut line = String::new();
        let bytes_read = self.child_out.read_line(&mut line)?;
        if bytes_read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "demangler process closed its standard output",
            ));
        }
        Ok(Cow::Owned(line.trim().into()))
    }

    fn stop(mut self) -> io::Result<()> {
        // Drop our copy of stdin so the demangler sees EOF and exits on its own.
        drop(self.child_in);
        // Ensure the child is dead and reap it to avoid a zombie.
        let _ = self.child.kill();
        self.child.wait()?;
        Ok(())
    }
}

/// Demangles rustc names, uses [rustc_demangle](https://docs.rs/rustc-demangle/) crate
pub struct RustDemangler {
    /// strips crate disambiguators
    disambiguator: Regex,
}
impl Default for RustDemangler {
    fn default() -> Self {
        Self::new()
    }
}

impl RustDemangler {
    /// Creates the Regex instance needed for later demangling.
    /// # Panics
    /// When regular expression is invalid.
    #[allow(
        clippy::unwrap_used,
        reason = "regex is known to compile fine, no panic"
    )]
    #[must_use]
    pub fn new() -> Self {
        Self {
            disambiguator: Regex::new(r"\[[0-9a-f]{5,16}\]::").unwrap(),
        }
    }
}
impl<'a> Demangler<'a, '_> for RustDemangler {
    fn demangle(&mut self, ident: &str) -> io::Result<Cow<'a, str>> {
        let demangled = demangle(ident).to_string();
        Ok(Cow::Owned(
            self.disambiguator.replace_all(&demangled, "::").to_string(),
        ))
    }

    fn stop(self) -> io::Result<()> {
        Ok(())
    }
}

/// Default demangler, does nothing to the identifier names.
pub struct NullDemangler {}
impl Default for NullDemangler {
    fn default() -> Self {
        Self::new()
    }
}

impl NullDemangler {
    /// constructs the `NullDemangler`
    #[must_use]
    pub fn new() -> Self {
        Self {}
    }
}
impl<'a, 'b> Demangler<'a, 'b> for NullDemangler {
    fn demangle(&'b mut self, ident: &'a str) -> io::Result<Cow<'a, str>> {
        Ok(Cow::Borrowed(ident))
    }

    fn stop(self) -> io::Result<()> {
        Ok(())
    }
}
