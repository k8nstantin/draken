//! How much of a disk is free, as the Mac's own program for it says.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::FREE;

/// How long the Mac may take to say it.
const LIMIT: Duration = Duration::from_secs(2); // constant: it takes a few thousandths of a second
/// How often is looked whether it has.
const LOOK: Duration = Duration::from_millis(1); // constant: short beside the time a program takes to start
/// The most of the answer that is read. constant: it is two lines.
const ANSWER: u64 = 4_096;

/// What follows when it is not known.
const NEXT: &str =
    "old lines are kept up to the usual limit, and it is asked again with the next file";

/// The bytes that are free on the disk of a folder; `None` when the Mac does not say.
#[must_use]
pub fn free_bytes(folder: &Path) -> Option<u64> {
    let mut asked = Command::new(FREE)
        .arg("-Pk")
        .arg(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .inspect_err(|error| tracing::warn!(%error, next = NEXT, "how much of the disk is free cannot be asked"))
        .ok()?; // safe-because: it was logged right above
    let end = Instant::now() + LIMIT; // clock-edge: another program is waited for
    // bounded-by: LIMIT
    while matches!(asked.try_wait(), Ok(None)) {
        // clock-edge: another program is waited for
        if Instant::now() > end {
            tracing::warn!(next = NEXT, "how much of the disk is free is not answered");
            if let Err(error) = asked.kill().and_then(|()| asked.wait().map(drop)) {
                tracing::warn!(%error, next = "it is left alone", "the program that was asked cannot be stopped");
            }
            return None;
        }
        thread::sleep(LOOK); // sync-context: the keeper's own thread
    }
    let mut answer = String::new();
    let said = asked.stdout.take()?.take(ANSWER);
    let read = { said }.read_to_string(&mut answer); // bounded-by: ANSWER
    read.ok().and_then(|_| parse(&answer)) // safe-because: no answer is an answer here
}

/// The kibibytes before the share that is used, in the second line.
fn parse(answer: &str) -> Option<u64> {
    let mut words = answer.lines().nth(1)?.split_whitespace().rev();
    words.find(|word| word.ends_with('%'))?;
    words.next()?.parse::<u64>().ok()?.checked_mul(1_024) // safe-because: `None` says that it is not known
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_also_when_a_name_has_spaces() {
        let head = "Filesystem   1024-blocks      Used Available Capacity  Mounted on\n";
        for name in ["/dev/disk3s5", "map auto home"] {
            let line = format!("{name}   971350180 874120000  50331648    95%    /System/Vol 1\n");
            assert_eq!(parse(&format!("{head}{line}")), Some(48 << 30));
        }
        for odd in ["", head, "a\nb c d\n"] {
            assert_eq!(parse(odd), None);
        }
    }

    #[test]
    fn this_mac_says_it_and_a_folder_that_is_not_there_has_none() {
        assert!(free_bytes(Path::new(env!("CARGO_MANIFEST_DIR"))).is_some_and(|free| free > 0));
        assert_eq!(free_bytes(Path::new("/no/such/folder")), None);
    }
}
