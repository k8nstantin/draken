//! The program from the outside: what it prints, and that it leaves nothing behind.

#[cfg(test)]
mod run {
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::PathBuf;
    use std::process::{Command, Output, Stdio};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime};

    use draken::config::{Config, Places};
    use draken::engine;
    use draken::error::Error;
    use draken::history::{Day, Prune, Pruned};
    use draken::mac::Mac;
    use draken::outside::Outside;

    /// A home folder that is gone after the test.
    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn draken(&self, words: &[&str]) -> Output {
            let mut command = Command::new(env!("CARGO_BIN_EXE_draken"));
            command
                .args(words)
                .env("HOME", &self.0)
                .env_remove("DRAKEN_TOKEN")
                .env_remove("DRAKEN_TTY");
            command.stdin(Stdio::null()).output().unwrap()
        }

        fn is_empty(&self) -> bool {
            fs::read_dir(&self.0).unwrap().next().is_none()
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn the_hooks_for_an_agent_are_json_and_nothing_is_written() {
        let home = Home::new("hooks");
        let shown = home.draken(&["agent-hooks"]);
        assert!(shown.status.success() && home.is_empty());
        let mut reader = Command::new("/usr/bin/plutil") // constant: the Mac's own reader of JSON
            .args([
                "-extract",
                "hooks.Notification.0.hooks.0.command",
                "raw",
                "-o",
                "-",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        reader
            .stdin
            .take()
            .unwrap()
            .write_all(&shown.stdout)
            .unwrap();
        let command = String::from_utf8(reader.wait_with_output().unwrap().stdout).unwrap();
        assert_eq!(
            command.trim(),
            format!("'{}' tell needs-you", env!("CARGO_BIN_EXE_draken"))
        );
    }

    #[test]
    fn telling_outside_draken_does_nothing() {
        let home = Home::new("outside");
        let told = home.draken(&["tell", "needs-you"]);
        assert!(
            told.status.success()
                && told.stdout.is_empty()
                && told.stderr.is_empty()
                && home.is_empty()
        );
        let wrong = home.draken(&["tell", "hungry"]);
        assert_eq!(wrong.status.code(), Some(1), "2 would stop Claude Code");
        assert!(
            String::from_utf8(wrong.stderr)
                .unwrap()
                .contains("needs-you, working")
        );
    }

    #[test]
    fn the_settings_in_force_are_printed_and_the_refused_ones_named() {
        let home = Home::new("settings");
        fs::create_dir_all(home.0.join(".config/draken")).unwrap();
        fs::write(
            home.0.join(".config/draken/config.toml"),
            "rain = 0.25\nfont_size = \"big\"\ncolour = 1",
        )
        .unwrap();
        let shown = String::from_utf8(home.draken(&["--settings"]).stdout).unwrap();
        for line in [
            "rain = 0.25\n",
            "font_size = 15.0\n",
            "# refused: font_size",
            "# refused: colour",
        ] {
            assert!(shown.contains(line), "{line}\n{shown}");
        }
        let names = shown.lines().filter(|line| line.contains(" = ")).count();
        assert_eq!(names, Config::NAMES.len());
    }

    #[test]
    fn what_is_not_understood_is_answered_with_help() {
        let home = Home::new("help");
        assert_eq!(home.draken(&["--nonsense"]).status.code(), Some(1));
        let help = String::from_utf8(home.draken(&["--help"]).stdout).unwrap();
        assert!(help.contains("agent-hooks") && home.is_empty());
    }

    /// How wide and how high a PNG says it is, in its first chunk.
    fn sides_of(png: &[u8]) -> Option<[u32; 2]> {
        let number = |from: usize| {
            let four: [u8; 4] = png.get(from..from + 4)?.try_into().ok()?;
            Some(u32::from_be_bytes(four))
        };
        png.starts_with(b"\x89PNG\r\n\x1a\n")
            .then_some(())
            .and_then(|()| Some([number(16)?, number(20)?]))
    }

    /// The icon is drawn from the octopus in src/sprites.rs by a script that finds it by its name. When the five other
    /// monsters went, the name changed, the script found nothing, and the app could not be built.
    #[test]
    fn the_icon_script_finds_the_octopus_and_draws_the_ten_pictures_of_the_icon() {
        let folder = Home::new("icon");
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("macos/icon.py");
        let drawn = Command::new("python3")
            .arg(&script)
            .arg(&folder.0)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&drawn.stderr);
        assert!(drawn.status.success(), "the icon script says: {said}");
        for size in [16_u32, 32, 128, 256, 512] {
            for (mark, side) in [("", size), ("@2x", size * 2)] {
                let name = format!("icon_{size}x{size}{mark}.png");
                let picture = fs::read(folder.0.join(&name)).unwrap();
                assert_eq!(sides_of(&picture), Some([side, side]), "{name}");
            }
        }
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 10);
    }

    #[test]
    fn the_saved_text_is_read_and_pruned_under_the_home_and_what_is_gone_is_not_opened() {
        let home = Home::new("saved");
        let mac = Mac::new(Places::under(home.0.clone()), engine::start);
        assert_eq!(mac.read_saved("~/draken").unwrap(), None);
        let none = Prune {
            folder: "~/draken".to_owned(),
            older_than: Duration::from_secs(86_400),
            running: Vec::new(),
        };
        assert_eq!(mac.prune_saved(&none).unwrap(), Pruned::default());
        assert!(home.is_empty(), "looking makes no folder");
        let day = home.0.join("draken/2020-01-02");
        fs::create_dir_all(&day).unwrap();
        let old = day.join("019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_shop.txt");
        let young = day.join("019b5164-e0b8-7f06-8c19-a4d27e905b3c.txt");
        fs::write(&old, "old text\n").unwrap();
        fs::write(&young, "young\n").unwrap();
        // A date of 1971: older than any time, whatever the clock of the Mac says.
        let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(365 * 86_400);
        let file = File::options().write(true).open(&old).unwrap();
        file.set_modified(long_ago).unwrap();
        let held = Day {
            name: "2020-01-02".to_owned(),
            files: 2,
            bytes: 15,
        };
        assert_eq!(mac.read_saved("~/draken").unwrap(), Some(vec![held]));
        let pruned = mac.prune_saved(&none).unwrap();
        assert_eq!((pruned.deleted, pruned.young, pruned.seen()), (1, 1, 2));
        assert!(!old.exists() && young.exists());
        // A folder that is gone, and a name that is no day, are refused before the Finder is asked.
        for (folder, day) in [
            ("~/draken", Some("2020-01-03")),
            ("~/draken", Some("../..")),
            ("~/draken", Some("2020-01-02/..")),
            ("~/nowhere", None),
        ] {
            let opened = mac.open_folder(folder, day);
            assert!(
                matches!(
                    opened,
                    Err(Error::File {
                        doing: "opening",
                        ..
                    })
                ),
                "{folder} {day:?}"
            );
        }
        fs::remove_dir_all(home.0.join("draken")).unwrap();
    }

    #[test]
    fn the_files_of_the_mac_are_read_written_and_bounded() {
        let home = Home::new("files");
        let places = Places::under(home.0.clone());
        let mac: Arc<dyn Outside> = Arc::new(Mac::new(places.clone(), engine::start));
        assert_eq!(mac.settings_stamp().unwrap(), None);
        assert_eq!(mac.read_settings(100).unwrap(), None);
        assert_eq!(mac.read_look(100).unwrap(), None);
        mac.write_look("rain = 0.5").unwrap();
        mac.write_look("rain = 0.6").unwrap();
        assert_eq!(mac.read_look(100).unwrap().as_deref(), Some("rain = 0.6"));
        assert!(matches!(
            mac.read_look(5),
            Err(Error::TooLarge { limit_bytes: 5, .. })
        ));
        assert_eq!(
            mac.read_look(10).unwrap().map(|text| text.len()),
            Some(10),
            "exactly the limit is not over it"
        );
        fs::write(&places.settings, [0xff, 0xfe]).unwrap();
        assert!(mac.settings_stamp().unwrap().is_some());
        assert!(
            matches!(mac.read_settings(100), Err(Error::File { .. })),
            "not text"
        );
        mac.write_zsh_part().unwrap();
        assert!(places.zsh.join(".zshenv").is_file());
        let left = fs::read_dir(places.look.parent().unwrap()).unwrap().count();
        assert_eq!(left, 2, "no half-written file is left");
    }
}
