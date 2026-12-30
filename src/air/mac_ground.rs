//! What the talk with a phone needs of the Mac, carried out: two of its own programs, three small files that only the
//! operator can read, and its random numbers.

use std::any::Any;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Read, Write};
use std::net::Ipv4Addr;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use objc2_foundation::{NSActivityOptions, NSProcessInfo, ns_string};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::air::ground::{Ground, Kept};
use crate::air::identity::Identity;
use crate::config::{ADDRESS_OF, NAME_OF};
use crate::error::Error;
use crate::phone::gate::{Paired, PhoneId};
use crate::phone::proof::PhoneKey;

/// The key of this Mac. constant: a file of Draken's own.
const KEY: &str = "mac.key";
/// Its certificate. constant: a file of Draken's own.
const CERTIFICATE: &str = "mac.cert";
/// The phones. constant: a file of Draken's own.
const PHONE: &str = "phone.toml";
/// The largest of these files that is read, in bytes. constant: twice what the most phones take, 64 of 300 bytes.
const MOST_BYTES: usize = 65_536;
/// The most that is read of what a program says, in bytes. constant: an address or a name.
const SAID_BYTES: u64 = 1_024;
/// How often it is looked whether a program has ended. constant: the thread that waits has nothing else to do.
const LOOKS: Duration = Duration::from_millis(5); // constant: see above

/// What is kept of the phones as its file has it.
#[derive(Serialize, Deserialize)]
struct Written {
    is_on: bool,
    phones: Vec<Phone>,
}

#[derive(Serialize, Deserialize)]
struct Phone {
    id: PhoneId,
    name: String,
    key: String,
}

/// The Mac itself.
#[derive(Debug)]
pub struct MacGround {
    folder: PathBuf,
    random: SystemRandom,
}

impl MacGround {
    /// The Mac, with what is remembered in this folder.
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            random: SystemRandom::new(),
        }
    }

    /// Reads one of the files; none when it is not there.
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let path = self.folder.join(name);
        let file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(cause) => return Err(failed("reading", &path, cause)),
        };
        let mut bytes = Vec::new();
        // bounded-by: MOST_BYTES
        let read = file.take(MOST_BYTES as u64 + 1).read_to_end(&mut bytes);
        match read {
            Ok(_) if bytes.len() > MOST_BYTES => Err(Error::TooLarge {
                path,
                limit_bytes: MOST_BYTES,
            }),
            Ok(_) => Ok(Some(bytes)),
            Err(cause) => Err(failed("reading", &path, cause)),
        }
    }

    /// Writes one of the files whole, or leaves the one that was there.
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        let path = self.folder.join(name);
        let part = path.with_extension("part");
        let write = || {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&self.folder)?;
            remove(&part)?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&part)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            fs::rename(&part, &path)
        };
        write().map_err(|cause| failed("writing", &path, cause))
    }
}

fn failed(doing: &'static str, path: &Path, cause: io::Error) -> Error {
    let path = path.to_owned();
    Error::File { doing, path, cause }
}

/// Deletes a file; one that is not there is deleted.
fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// What a program of the Mac says in one line. One that takes longer than the limit is ended.
fn said(program: &'static str, arguments: &[&str], limit: Duration) -> Result<String, Error> {
    let refused = |cause| Error::Program {
        program: program.to_owned(),
        cause,
    };
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(refused)?;
    // clock-edge: a child process is waited for here
    let until = Instant::now() + limit;
    // bounded-by: the limit
    let status = loop {
        match child.try_wait().map_err(refused)? {
            Some(status) => break status,
            // clock-edge: a child process is waited for here
            None if Instant::now() >= until => {
                child.kill().map_err(refused)?;
                child.wait().map_err(refused)?;
                return Err(Error::Late { what: program });
            }
            // sync-context: a thread of the talk with the phone, which waits for this alone
            None => thread::sleep(LOOKS),
        }
    };
    let mut told = String::new();
    if let Some(output) = child.stdout.take() {
        let mut output = output.take(SAID_BYTES);
        // bounded-by: SAID_BYTES
        output.read_to_string(&mut told).map_err(refused)?;
    }
    let told = told.trim();
    if !status.success() || told.is_empty() {
        return Err(Error::Said {
            program,
            wrong: "it has no answer",
        });
    }
    Ok(told.to_owned())
}

impl Ground for MacGround {
    fn address(&self, interface: &str, limit: Duration) -> Result<Ipv4Addr, Error> {
        let told = said(ADDRESS_OF, &["getifaddr", interface], limit)?;
        told.parse().map_err(|_| Error::Said {
            program: ADDRESS_OF,
            wrong: "its answer is no address",
        })
    }

    fn name(&self, limit: Duration) -> Result<String, Error> {
        let told = said(NAME_OF, &["--get", "LocalHostName"], limit)?;
        let is_name = |sign: char| sign.is_ascii_alphanumeric() || sign == '-';
        if !told.chars().all(is_name) {
            return Err(Error::Said {
                program: NAME_OF,
                wrong: "its answer is no name",
            });
        }
        Ok(format!("{told}.local"))
    }

    fn kept(&self) -> Result<Kept, Error> {
        let Some(bytes) = self.read(PHONE)? else {
            return Ok(Kept::default());
        };
        let damaged = || Error::Damaged {
            path: self.folder.join(PHONE),
        };
        let text = String::from_utf8(bytes).map_err(|_| damaged())?;
        let written: Written = toml::from_str(&text).map_err(|_| damaged())?;
        let read = |phone: Phone| {
            Some(Paired {
                id: phone.id,
                name: phone.name,
                key: PhoneKey::read(&phone.key)?,
            })
        };
        let phones: Option<Vec<Paired>> = written.phones.into_iter().map(read).collect();
        Ok(Kept {
            phones: phones.ok_or_else(damaged)?,
            is_on: written.is_on,
        })
    }

    fn keep(&self, kept: &Kept) -> Result<(), Error> {
        let phone = |paired: &Paired| Phone {
            id: paired.id,
            name: paired.name.clone(),
            key: paired.key.written(),
        };
        let written = toml::to_string(&Written {
            is_on: kept.is_on,
            phones: kept.phones.iter().map(phone).collect(),
        });
        let written = written.map_err(|cause| {
            failed("writing", &self.folder.join(PHONE), io::Error::other(cause))
        })?;
        self.write(PHONE, written.as_bytes())
    }

    fn identity(&self) -> Result<Option<Identity>, Error> {
        let (Some(certificate), Some(key)) = (self.read(CERTIFICATE)?, self.read(KEY)?) else {
            return Ok(None);
        };
        Ok(Some(Identity { certificate, key }))
    }

    fn keep_identity(&self, identity: &Identity) -> Result<(), Error> {
        self.write(KEY, &identity.key)?;
        self.write(CERTIFICATE, &identity.certificate)
    }

    fn forget(&self) -> Result<(), Error> {
        // The phone first: whatever is left after a failure lets nobody in.
        let mut result = Ok(());
        for name in [PHONE, KEY, CERTIFICATE] {
            let path = self.folder.join(name);
            if let Err(cause) = remove(&path) {
                result = Err(failed("deleting", &path, cause));
            }
        }
        result
    }

    fn random(&self, into: &mut [u8]) -> Result<(), Error> {
        self.random.fill(into).map_err(|_| Error::Encryption {
            doing: "asking the Mac for random numbers",
            cause: "it has none".into(),
        })
    }

    fn stays_quick(&self) -> Box<dyn Any> {
        let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep;
        let reason = ns_string!("a phone is listened for");
        // The Mac ends it when its object is dropped.
        Box::new(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, reason))
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Deref;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use super::{CERTIFICATE, KEY, MacGround, PHONE, said};
    use crate::air::ground::{Ground, Kept};
    use crate::air::identity::Identity;
    use crate::error::Error;
    use crate::phone::gate::Paired;
    use crate::phone::proof::PhoneKey;
    use crate::phone::proof::tests::Signer;

    const LIMIT: Duration = Duration::from_secs(10);

    /// The Mac with a folder of its own, which goes with it.
    struct Stage {
        whole: PathBuf,
        ground: MacGround,
    }

    impl Deref for Stage {
        type Target = MacGround;

        fn deref(&self) -> &MacGround {
            &self.ground
        }
    }

    impl Drop for Stage {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.whole).unwrap_or_default();
        }
    }

    fn ground(of: &str) -> Stage {
        let whole = std::env::temp_dir().join(format!("draken-ground-{of}-{}", std::process::id()));
        let ground = MacGround::new(whole.join("phone"));
        Stage { whole, ground }
    }

    fn kept() -> Kept {
        let phone = |id| Paired {
            id,
            // The longest name there is, in the letters that take the most.
            name: format!("\"{}", "\u{1f600}".repeat(39)),
            key: PhoneKey::read(&Signer::made().key()).unwrap(),
        };
        // As many as the settings allow.
        Kept {
            phones: (1..=64).map(phone).collect(),
            is_on: true,
        }
    }

    #[test]
    fn what_is_kept_is_read_back_and_only_the_operator_can_read_it() {
        let ground = ground("kept");
        assert_eq!(ground.kept().unwrap(), Kept::default());
        assert_eq!(ground.identity().unwrap(), None);
        let (kept, identity) = (kept(), Identity::make().unwrap());
        ground.keep(&kept).unwrap();
        ground.keep(&kept).unwrap();
        ground.keep_identity(&identity).unwrap();
        assert_eq!(ground.kept().unwrap(), kept);
        assert_eq!(ground.identity().unwrap(), Some(identity));
        let mode = |path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(ground.folder.clone()), 0o700);
        for name in [KEY, CERTIFICATE, PHONE] {
            assert_eq!(mode(ground.folder.join(name)), 0o600, "{name}");
        }
        assert_eq!(std::fs::read_dir(&ground.folder).unwrap().count(), 3);
        ground.forget().unwrap();
        ground.forget().unwrap();
        assert_eq!(std::fs::read_dir(&ground.folder).unwrap().count(), 0);
    }

    #[test]
    fn a_damaged_file_is_told_and_pairs_nobody() {
        let ground = ground("damaged");
        ground.keep(&kept()).unwrap();
        for bytes in [
            &b"name = 7"[..],
            b"\xff",
            b"is_on=true\n[[phones]]\nid=1\nname=\"a\"\nkey=\"b\"",
        ] {
            std::fs::write(ground.folder.join(PHONE), bytes).unwrap();
            assert!(matches!(ground.kept(), Err(Error::Damaged { .. })));
        }
        std::fs::write(ground.folder.join(PHONE), vec![b' '; 65_537]).unwrap();
        assert!(matches!(ground.kept(), Err(Error::TooLarge { .. })));
    }

    #[test]
    fn a_program_that_hangs_is_ended_and_one_without_an_answer_is_told() {
        let began = Instant::now();
        let hangs = said("/bin/sleep", &["20"], Duration::from_millis(50));
        assert!(matches!(hangs, Err(Error::Late { .. })));
        assert!(began.elapsed() < Duration::from_secs(5));
        assert!(matches!(
            said("/usr/bin/true", &[], LIMIT),
            Err(Error::Said { .. })
        ));
        assert!(matches!(
            said("/no/such", &[], LIMIT),
            Err(Error::Program { .. })
        ));
        assert_eq!(said("/bin/echo", &["a b"], LIMIT).unwrap(), "a b");
    }

    #[test]
    fn random_bytes_are_others_each_time() {
        let ground = ground("random");
        let (mut one, mut other) = ([0; 32], [0; 32]);
        ground.random(&mut one).unwrap();
        ground.random(&mut other).unwrap();
        assert_ne!(one, other);
    }
}
