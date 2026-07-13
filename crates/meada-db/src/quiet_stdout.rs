#[cfg(unix)]
mod platform {
    use std::fs::OpenOptions;
    use std::io;
    use std::os::unix::io::AsRawFd;

    pub struct StdoutGuard {
        saved: i32,
    }

    impl StdoutGuard {
        pub fn new() -> io::Result<Self> {
            let devnull = OpenOptions::new().write(true).open("/dev/null")?;
            let stdout_fd = io::stdout().as_raw_fd();
            let saved = unsafe { libc::dup(stdout_fd) };
            if saved == -1 {
                return Err(io::Error::last_os_error());
            }
            if unsafe { libc::dup2(devnull.as_raw_fd(), stdout_fd) } == -1 {
                unsafe {
                    libc::close(saved);
                }
                return Err(io::Error::last_os_error());
            }
            Ok(Self { saved })
        }
    }

    impl Drop for StdoutGuard {
        fn drop(&mut self) {
            let stdout_fd = io::stdout().as_raw_fd();
            unsafe {
                libc::dup2(self.saved, stdout_fd);
                libc::close(self.saved);
            }
        }
    }
}

#[cfg(unix)]
pub use platform::StdoutGuard;

#[cfg(not(unix))]
pub struct StdoutGuard;

#[cfg(not(unix))]
impl StdoutGuard {
    pub fn new() -> std::io::Result<Self> {
        Ok(Self)
    }
}
