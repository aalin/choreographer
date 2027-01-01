//! Reading what a program writes, line by line, until it ends.

use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::{Errno, ioctl_fionread};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

/// The output of a program. A thread reads it, so the program never waits for us.
pub(crate) struct Lines {
    lines: Receiver<String>,
    /// Tells the thread that the program has ended.
    ended: UnixStream,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Line(String),
    /// Nothing came in this time, and the program goes on.
    Silence,
    /// Everything was read.
    End,
}

impl Lines {
    pub(crate) fn of(output: impl Read + AsFd + Send + 'static) -> io::Result<Self> {
        let (ended, is_told) = UnixStream::pair()?;
        let (sender, lines) = channel();
        let output = BufReader::new(UntilEnd {
            output,
            is_told,
            left: None,
        });
        thread::spawn(move || {
            for line in output.split(b'\n').map_while(Result::ok) {
                let line = String::from_utf8_lossy(&line).into_owned();
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Ok(Self { lines, ended })
    }

    /// Waits for the next line, but not longer than `limit`. `has_ended` says whether the program
    /// has ended. What it started may keep its output open, so that alone would not show it.
    pub(crate) fn next(
        &mut self,
        limit: Duration,
        has_ended: impl FnOnce() -> io::Result<bool>,
    ) -> io::Result<Next> {
        match self.lines.recv_timeout(limit) {
            Ok(line) => return Ok(Next::Line(line)),
            Err(RecvTimeoutError::Disconnected) => return Ok(Next::End),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if !has_ended()? {
            return Ok(Next::Silence);
        }
        // Its last lines can have come since the time was over, so the thread reads what is there,
        // and then it ends. It may have ended already, and then this fails.
        let _ = self.ended.write_all(&[0]);
        Ok(self.lines.recv().map_or(Next::End, Next::Line))
    }
}

/// Reads until the other side closes, or until everything was read that was there when we were told
/// that the program has ended.
struct UntilEnd<R> {
    output: R,
    is_told: UnixStream,
    /// How many bytes are still to be read, once we were told.
    left: Option<u64>,
}

impl<R: Read + AsFd> Read for UntilEnd<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.left.is_none() {
            let mut both = [
                PollFd::new(&self.output, PollFlags::IN),
                PollFd::new(&self.is_told, PollFlags::IN),
            ];
            while let Err(error) = poll(&mut both, None) {
                if error != Errno::INTR {
                    return Err(error.into());
                }
            }
            if !both[1].revents().is_empty() {
                self.left = Some(ioctl_fionread(&self.output)?);
            }
        }
        match &mut self.left {
            Some(left) => {
                let count = (&mut self.output).take(*left).read(buffer)?;
                *left -= count as u64;
                Ok(count)
            }
            None => self.output.read(buffer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_lines_count_although_the_time_was_over_and_the_output_stays_open() {
        let (output, mut program) = io::pipe().unwrap();
        let mut lines = Lines::of(output).unwrap();
        // The program writes and ends just after we have waited in vain.
        let ends = || {
            program.write_all(b"one\ntwo\nthree")?;
            Ok(true)
        };
        let next = lines.next(Duration::ZERO, ends).unwrap();
        assert_eq!(next, Next::Line("one".into()));
        let mut rest = || lines.next(Duration::ZERO, || Ok(true)).unwrap();
        assert_eq!(rest(), Next::Line("two".into()));
        assert_eq!(rest(), Next::Line("three".into()));
        // Something that the program started still has the other end.
        assert_eq!(rest(), Next::End);
        drop(program);
    }
}
