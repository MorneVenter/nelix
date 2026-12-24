//! Running a program so that it can be stopped together with everything it started.

pub use imp::*;

#[cfg(unix)]
mod imp {
    use rustix::{
        process::{Pid, Signal, WaitId, WaitIdOptions},
        termios,
    };
    use std::{fs::File, io, os::unix::process::CommandExt, process::Command};

    /// Makes the program that `command` starts the leader of a [`ProcessGroup`].
    pub fn lead_new_group(command: &mut Command) {
        command.process_group(0);
    }

    /// A program started with [`lead_new_group`], and everything it started in turn.
    #[derive(Debug, Clone, Copy)]
    pub struct ProcessGroup(Pid);

    impl ProcessGroup {
        /// The group led by the child process with this ID.
        pub fn led_by(child: u32) -> Option<Self> {
            i32::try_from(child).ok().and_then(Pid::from_raw).map(Self)
        }

        /// Kills every process in the group. Does nothing if they have all exited.
        pub fn kill(&self) {
            let _ = rustix::process::kill_process_group(self.0, Signal::KILL);
        }

        /// Whether the leader is suspended. A group in the background is suspended when it reads
        /// from the terminal or changes its settings, as any full-screen program does.
        pub fn is_stopped(&self) -> bool {
            let options = WaitIdOptions::STOPPED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
            matches!(
                rustix::process::waitid(WaitId::Pid(self.0), options),
                Ok(Some(status)) if status.stopped()
            )
        }

        /// Puts the group in the foreground of the terminal and resumes it. The terminal goes
        /// back to its current foreground group when the result is dropped.
        pub fn lend_terminal(&self) -> io::Result<LentTerminal> {
            let terminal = File::open("/dev/tty")?;
            let owner = termios::tcgetpgrp(&terminal)?;
            set_foreground(&terminal, self.0)?;
            let lent = LentTerminal { terminal, owner };
            rustix::process::kill_process_group(self.0, Signal::CONT)?;
            Ok(lent)
        }
    }

    /// The terminal while another program uses it. Dropping this takes it back.
    #[derive(Debug)]
    pub struct LentTerminal {
        terminal: File,
        owner: Pid,
    }

    impl Drop for LentTerminal {
        fn drop(&mut self) {
            let _ = set_foreground(&self.terminal, self.owner);
        }
    }

    /// Like `tcsetpgrp`, but also works while this process is in the background. The system would
    /// otherwise suspend it with `SIGTTOU`.
    fn set_foreground(terminal: &File, group: Pid) -> io::Result<()> {
        // SAFETY: Both sets are initialized by `sigemptyset` or `pthread_sigmask` before they are
        // read, and the pointers to them are valid for each call. Only the mask of this thread
        // changes, and it is restored below.
        let previous = unsafe {
            let mut blocked = std::mem::zeroed();
            let mut previous = std::mem::zeroed();
            libc::sigemptyset(&mut blocked);
            libc::sigaddset(&mut blocked, libc::SIGTTOU);
            libc::pthread_sigmask(libc::SIG_BLOCK, &blocked, &mut previous);
            previous
        };
        let result = termios::tcsetpgrp(terminal, group);
        // SAFETY: `previous` was filled in by the call above.
        unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &previous, std::ptr::null_mut()) };
        Ok(result?)
    }
}

#[cfg(not(unix))]
mod imp {
    use std::{
        io,
        process::{Command, Stdio},
    };

    /// Prepares `command` to start the leader of a [`ProcessGroup`].
    pub fn lead_new_group(_command: &mut Command) {}

    /// A program and everything it started in turn.
    #[derive(Debug, Clone, Copy)]
    pub struct ProcessGroup(u32);

    impl ProcessGroup {
        /// The group led by the child process with this ID.
        pub fn led_by(child: u32) -> Option<Self> {
            Some(Self(child))
        }

        /// Kills the leader and its descendants. The leader must still be running, because they
        /// are found through it. Waits for `taskkill`, so don't call this on the main thread.
        pub fn kill(&self) {
            let _ = Command::new("taskkill")
                .args(["/T", "/F", "/PID", &self.0.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }

        /// Always `false`: only Unix suspends programs that use the terminal in the background.
        pub fn is_stopped(&self) -> bool {
            false
        }

        /// Not supported on this platform.
        pub fn lend_terminal(&self) -> io::Result<LentTerminal> {
            Err(io::ErrorKind::Unsupported.into())
        }
    }

    /// The terminal while another program uses it.
    #[derive(Debug)]
    pub struct LentTerminal {}
}

#[cfg(all(test, unix))]
mod test {
    use super::*;
    use std::{
        io::Read,
        process::{Command, Stdio},
    };

    #[test]
    fn killing_a_group_also_kills_what_the_leader_started() {
        let mut command = Command::new("sh");
        command
            .args(["-c", "sleep 60 & echo started; wait"])
            .stdout(Stdio::piped());
        lead_new_group(&mut command);
        let mut child = command.spawn().unwrap();
        let group = ProcessGroup::led_by(child.id()).unwrap();

        let mut stdout = child.stdout.take().unwrap();
        stdout.read_exact(&mut [0; 8]).unwrap();
        assert!(!group.is_stopped());
        group.kill();
        assert!(!child.wait().unwrap().success());

        // `sleep` holds the other end of the pipe, so this returns only once it is gone too.
        let start = std::time::Instant::now();
        stdout.read_to_end(&mut Vec::new()).unwrap();
        assert!(start.elapsed() < std::time::Duration::from_secs(30));
    }
}
