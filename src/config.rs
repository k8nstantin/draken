//! Every parameter of Draken: its name, its fallback, the shape it must have and when a change of it takes effect.
//!
//! This is the only file that holds a value the operator may want different. The settings file is TOML; a section
//! `[look]` reads the same as no section, so what the preview page copies can be pasted as it is.

use std::path::{Path, PathBuf};
use std::time::Duration;

pub use crate::choices::{Effects, Kind, NewLook, OptionAsAlt, Prompt, Sign, Start, Tab};
use crate::kept::{Bytes, Folder, History, Kept};
use crate::look::{BACKGROUND, LETTERS};
use crate::palettes::{follows_letters, table};
use crate::shape::{
    Between, Check, Choice, Colours, Control, Flag, Live, Millis, Refusal, Secs, Shape, Signed,
    Text, Whole, adopt, flat, take, unknown,
};
use crate::theme::{Colour, Palette};
use crate::ttl::{Time, Ttl};

/// The strongest glow, as a multiple of the usual one.
pub const GLOW_MOST: f32 = 3.0;

/// How solid the dark behind the drum is at first, and from where on the ground of a picture is solid: the veil of
/// before issue 34, 176 of 255.
pub const DRUM_OPACITY: f32 = 0.69;

/// So many steps the drum gets smaller at most. constant: the steps of a tenth each from its first height down to half
/// of the smallest of before issue 34, which `turn` holds.
pub const DRUM_SMALLEST: i32 = -11;
/// So many steps the drum gets larger at most. constant: the pictures above and below are still seen on the screen.
pub const DRUM_LARGEST: i32 = 7;

/// The widest fire in points: the room there is between the edge of a split and its letters.
pub const FIRE_MOST: f32 = 12.0;

/// One parameter as `draken --settings` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its name.
    pub name: &'static str,
    /// Its value, written as in the settings file.
    pub value: String,
    /// When a change takes effect.
    pub live: Live,
}

/// What the settings panel knows of a parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct About {
    /// Its name.
    pub name: &'static str,
    /// What it does, in one line.
    pub does: &'static str,
    /// The tab it stands in.
    pub tab: Tab,
    /// What it is changed with.
    pub control: Control,
    /// What is allowed, in words.
    pub wants: String,
    /// When a change takes effect.
    pub live: Live,
}

macro_rules! parameters {
    ($( #[doc = $doc:expr] $name:ident: $kind:ty = $fallback:expr, $check:expr, $live:ident, $tab:ident; )+) => {
        /// The parameters in force.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Config { $( #[doc = $doc] pub $name: $kind, )+ }

        impl Default for Config {
            fn default() -> Self {
                Self { $( $name: $fallback, )+ }
            }
        }

        impl Config {
            /// The names of all parameters.
            pub const NAMES: &'static [&'static str] = &[$( stringify!($name), )+];

            /// Reads a table: what is missing or of the wrong shape runs on its fallback, and the wrong ones are named.
            #[must_use]
            pub fn read(table: &toml::Table) -> (Self, Vec<Refusal>) {
                let table = &flat(table);
                let mut config = Self::default();
                let mut refused = Vec::new();
                $( take(table, stringify!($name), &$check, &mut config.$name, &mut refused); )+
                unknown(table, Self::NAMES, &mut refused);
                config.hold_together();
                config.wear_palette(table);
                (config, refused)
            }

            /// Takes the new values that may change while running; answers the names of those that must wait for a restart.
            pub fn adopt(&mut self, new: &Self) -> Vec<&'static str> {
                let mut waiting = Vec::new();
                $( adopt(&mut self.$name, &new.$name, (stringify!($name), Live::$live), &mut waiting); )+
                waiting
            }

            /// Every parameter with its value in force.
            #[must_use]
            pub fn entries(&self) -> Vec<Entry> {
                vec![$( Entry { name: stringify!($name), value: self.$name.written(stringify!($name)), live: Live::$live }, )+]
            }

            /// What a parameter should be, when this value is not taken for it.
            #[must_use]
            pub fn refusal(name: &str, value: &toml::Value) -> Option<String> {
                let table = std::iter::once((name.to_owned(), value.clone())).collect();
                Self::read(&table).1.pop().map(|refusal| refusal.wants)
            }

            /// Every parameter as the settings panel shows it.
            #[must_use]
            pub fn about() -> Vec<About> {
                vec![$( About {
                    name: stringify!($name),
                    does: $doc.trim_ascii(),
                    tab: Tab::$tab,
                    control: Check::<$kind>::control(&$check),
                    wants: Check::<$kind>::wants(&$check),
                    live: Live::$live,
                }, )+]
            }
        }
    };
}

const fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

const fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn colours(list: &[u32]) -> Vec<Colour> {
    list.iter().copied().map(Colour::hex).collect()
}

parameters! {
    /// The colour of the letters, the rain, the monster and the fire.
    letters: Colour = Colour::hex(0x4f_d8_ff), Colours::ONE, Yes, Look;
    /// The colour of the background.
    background: Colour = Colour::BLACK, Colours::ONE, Yes, Look;
    /// How solid the letters are.
    letters_opacity: f32 = 1.0, Between(0.0, 1.0), Yes, Glass;
    /// How solid the background is.
    background_opacity: f32 = 0.38, Between(0.0, 1.0), Yes, Look;
    /// Where the background goes the first time it is flipped to see-through.
    glass_opacity: f32 = 0.0, Between(0.0, 1.0), Yes, Glass;
    /// One step of the opacity keys.
    opacity_step: f32 = 0.1, Between(0.01, 0.5), Yes, Glass;
    /// How solid the dark behind the drum is; Cmd [ and Cmd ] in the drum change it.
    drum_opacity: f32 = DRUM_OPACITY, Between(0.0, 1.0), Yes, Glass;
    /// Blur what is behind the window.
    glass_blur: bool = false, Flag, Yes, Glass;
    /// Whether a click with Cmd on a Draken window behind brings it to the front.
    click_through: bool = true, Flag, Yes, Glass;
    /// The faintest the cursor gets.
    cursor_floor: f32 = 0.3, Between(0.0, 1.0), Yes, Glass;
    /// The faintest the letters are when Draken starts.
    letters_start_floor: f32 = 0.3, Between(0.0, 1.0), No, Glass;
    /// What Cmd L goes through, and the colours the menu offers.
    letter_colours: Vec<Colour> = colours(&[0x4f_d8_ff, 0x00_ff_41, 0xff_b0_00, 0xff_4f_a3, 0xb9_ff_00, 0xff_ff_ff]), Colours::LIST, Yes, Look;
    /// What Cmd Shift L goes through.
    background_colours: Vec<Colour> = colours(&[0x00_00_00, 0x00_1a_08, 0x0a_0d_1f, 0x1c_00_10, 0x1a_12_00, 0x10_10_10]), Colours::LIST, Yes, Look;
    /// The palette: a background, the letters and the 16 basic colours programs get.
    palette: Palette = Palette::Draken, Choice, Yes, Look;
    /// The letters of the second, third and further windows, with new_look on next.
    stack_colours: Vec<Colour> = colours(&[0x00_ff_41, 0xff_b0_00, 0xff_4f_a3, 0xb9_ff_00, 0x4f_d8_ff]), Colours::LIST, NewTerminals, Look;
    /// Whether a new window has the theme Draken starts with, or the next one.
    new_look: NewLook = NewLook::Start, Choice, NewTerminals, Look;
    /// What Draken shows when it starts: the drum with Draken itself on its front, or a terminal at once.
    start: Start = Start::Drum, Choice, No, Look;
    /// How many steps the drum is from its first size; Cmd + and Cmd - in the drum change it.
    drum_steps: i32 = 0, Signed(DRUM_SMALLEST, DRUM_LARGEST), Yes, Look;
    /// How wide the fire around the selected split is, in points; 0 makes it a plain line.
    fire_width: f32 = 6.0, Between(0.0, FIRE_MOST), Yes, Look;
    /// How wide the edge is that resizes a window, in points; 0 is none.
    edge_points: f32 = 16.0, Between(0.0, 60.0), Yes, Look;
    /// The font, one with letters of equal width.
    font: String = FALLBACK_FONT.to_owned(), Text(1, 100), Yes, Text;
    /// The size of the letters in points.
    font_size: f32 = 15.0, Between(4.0, 200.0), Yes, Text;
    /// The smallest size the keys reach.
    size_min: f32 = 6.0, Between(4.0, 200.0), Yes, Text;
    /// The largest size the keys reach.
    size_max: f32 = 72.0, Between(4.0, 200.0), Yes, Text;
    /// The height of a row, as a multiple of the size of the letters.
    line_height: f32 = 1.2, Between(1.0, 2.0), Yes, Text;
    /// How much the picture is dressed up.
    effects: Effects = Effects::Glow, Choice, Yes, Look;
    /// How strong the glow is; 1 is the usual, 0 is none.
    glow: f32 = 1.0, Between(0.0, GLOW_MOST), Yes, Look;
    /// One step of the glow keys.
    glow_step: f32 = 0.25, Between(0.05, 1.0), Yes, Look;
    /// How much rain falls; 0 is none.
    rain: f32 = 0.45, Between(0.0, 1.0), Yes, Look;
    /// Whether the monster moves; its moods show either way.
    monster_moves: bool = true, Flag, Yes, Monster;
    /// Whose prompt is shown.
    prompt: Prompt = Prompt::Monster, Choice, No, Monster;
    /// What stands after the monster.
    sign: Sign = Sign::Code, Choice, Yes, Monster;
    /// How long the background and the letters take to fade.
    glass_fade_ms: Duration = ms(250), Millis(0, 5_000), Yes, Glass;
    /// How long a dissolve that was let go takes to settle.
    dissolve_settle_ms: Duration = ms(300), Millis(0, 5_000), Yes, Motion;
    /// How long new letters flicker.
    decode_ms: Duration = ms(120), Millis(0, 2_000), Yes, Motion;
    /// Above this many new letters at once none flickers.
    decode_max_cells: usize = 400, Whole(0, 100_000), Yes, Motion;
    /// How long after a key new letters do not flicker.
    typing_quiet_ms: Duration = ms(150), Millis(0, 5_000), Yes, Motion;
    /// How long a bell jolts the picture.
    glitch_ms: Duration = ms(180), Millis(0, 2_000), Yes, Motion;
    /// How long the streak behind the cursor stays.
    streak_ms: Duration = ms(160), Millis(0, 2_000), Yes, Motion;
    /// Without a key for this long the rain takes over; 0 is never.
    idle_rain_secs: Duration = secs(300), Secs(0, 86_400), Yes, Motion;
    /// Without a key for this long the monster sleeps.
    asleep_secs: Duration = secs(60), Secs(1, 86_400), Yes, Monster;
    /// How long after a key the monster watches the operator type.
    typing_ms: Duration = ms(700), Millis(0, 10_000), Yes, Monster;
    /// How long the monster is glad of a command that ended well.
    done_ms: Duration = ms(1_500), Millis(0, 60_000), Yes, Monster;
    /// Whether an agent that needs the operator raises a Mac notification.
    notify: bool = true, Flag, Yes, Shell;
    /// How long a line on the screen stays.
    notice_secs: Duration = secs(3), Secs(1, 60), Yes, Shell;
    /// Whether closing a terminal asks to save its text.
    ask_save: bool = true, Flag, Yes, Saving;
    /// Where the folders of the days are made, for saved text.
    save_folder: String = "~/draken".to_owned(), Folder(1_024), Yes, Saving;
    /// How long saving the text of one terminal may take.
    save_timeout_secs: Duration = secs(120), Secs(5, 3_600), No, Saving;
    /// How much old text of each terminal is kept on the disk; 0 is none.
    history_max_bytes: Kept = Kept::Bytes(2 << 30), History(1 << 40), Yes, Saving;
    /// How long saved text is kept: "forever", or days or hours as "30 days" or "12 hours"; what is older is deleted.
    history_ttl: Ttl = Ttl::Forever, Time, No, Saving;
    /// How often the saved text is looked through while it has a time.
    history_check_secs: Duration = secs(3_600), Secs(60, 86_400), No, Saving;
    /// What always stays free on the disk; before that the oldest text goes.
    disk_free_min_bytes: u64 = 10 << 30, Bytes(1 << 30, 100 << 30), Yes, Saving;
    /// The program to run; empty is the operator's own shell.
    shell: String = String::new(), Text(0, 1_000), NewTerminals, Shell;
    /// The locale, where none is set.
    lang: String = "en_US.UTF-8".to_owned(), Text(1, 100), NewTerminals, Shell;
    /// Which Option keys act as Alt.
    option_as_alt: OptionAsAlt = OptionAsAlt::Left, Choice, Yes, Shell;
    /// What Shift Return sends.
    shift_return: String = "\u{1b}\r".to_owned(), Text(1, 32), Yes, Shell;
    /// How wide the window opens, in letters.
    start_columns: usize = 110, Whole(20, 500), No, Text;
    /// How high the window opens, in rows.
    start_rows: usize = 32, Whole(5, 200), No, Text;
    /// How soon a second click makes a double click.
    double_click_ms: Duration = ms(400), Millis(50, 2_000), Yes, Shell;
    /// How long the mouse is held still on a window until it moves it; 0 is never.
    grab_hold_ms: Duration = ms(500), Millis(0, 5_000), Yes, Shell;
    /// How far to scroll, in points, for a whole dissolve.
    dissolve_points: f32 = 400.0, Between(50.0, 5_000.0), Yes, Motion;
    /// The most frames in a second.
    fps_max: u32 = 60, Whole(1, 240), Yes, Motion;
    /// The frames in a second while only rain and monsters move.
    effects_fps: u32 = 30, Whole(1, 240), Yes, Motion;
    /// The most frames in a second while another app is in front.
    unfocused_fps: u32 = 10, Whole(1, 240), Yes, Motion;
    /// The port at which Draken listens for the phone; Turn off and Turn on in the menu take a new one.
    phone_port: u32 = 47_365, Whole(1_024, 65_535), Yes, Phone;
    /// The interface of this Mac whose address that is.
    phone_interface: String = "en0".to_owned(), Text(1, 15), Yes, Phone;
    /// An address in place of that one; empty is none.
    phone_address: String = String::new(), Text(0, 45), Yes, Phone;
    /// The page that the QR code opens: it installs the app and connects it.
    phone_page: String = "https://k8nstantin.github.io/draken/phone/".to_owned(), Text(1, 200), Yes, Phone;
    /// How long a QR code is good: the app may have to be installed in that time.
    phone_code_secs: Duration = secs(600), Secs(30, 1_800), Yes, Phone;
    /// How long somebody who is not known may take for the finger.
    phone_finger_secs: Duration = secs(60), Secs(10, 300), Yes, Phone;
    /// How soon the cards of the phone may change again.
    phone_drum_ms: Duration = ms(500), Millis(100, 10_000), Yes, Phone;
    /// How soon the screen of the terminal that is open on the phone may change again.
    phone_screen_ms: Duration = ms(100), Millis(30, 5_000), Yes, Phone;
    /// How long a phone that was lost holds the size of the terminal it had open.
    phone_hold_secs: Duration = secs(30), Secs(0, 600), Yes, Phone;
    /// The pause between a line from the phone and its Return.
    phone_return_ms: Duration = ms(60), Millis(0, 1_000), Yes, Phone;
    /// When it is looked at what came of an answer from the phone.
    phone_check_ms: Duration = ms(700), Millis(200, 5_000), Yes, Phone;
    /// How often the phone says that it is there.
    phone_alive_secs: Duration = secs(15), Secs(5, 60), Yes, Phone;
    /// After what silence the phone is gone.
    phone_quiet_secs: Duration = secs(45), Secs(15, 300), Yes, Phone;
    /// How long a handshake, a write to the phone or a question to the Mac may take.
    phone_send_secs: Duration = secs(10), Secs(1, 60), Yes, Phone;
    /// How many that are not known are heard at once.
    phone_doors: usize = 4, Whole(1, 16), Yes, Phone;
    /// How many phones and tablets are paired at most.
    phone_most: usize = 16, Whole(1, 64), Yes, Phone;
    /// The largest message from the phone.
    phone_message_max_bytes: usize = 65_536, Whole(4_096, 1_048_576), Yes, Phone;
    /// How often the address of this Mac is looked at.
    phone_look_secs: Duration = secs(30), Secs(5, 3_600), Yes, Phone;
    /// The longest wait after it could not listen.
    phone_look_max_secs: Duration = secs(300), Secs(30, 3_600), Yes, Phone;
    /// The longest wait of an address that was refused.
    phone_refuse_max_secs: Duration = secs(60), Secs(1, 3_600), Yes, Phone;
    /// The wait after the first frame that failed.
    frame_retry_secs: Duration = secs(1), Secs(1, 60), Yes, Limits;
    /// The longest wait after frames that failed.
    frame_retry_max_secs: Duration = secs(30), Secs(1, 3_600), Yes, Limits;
    /// The most windows.
    windows_max: usize = 16, Whole(1, 64), Yes, Limits;
    /// The most in one terminal with its splits, the virtual ones too.
    stack_max: usize = 32, Whole(1, 64), No, Limits;
    /// How many terminals of the stack are drawn.
    stack_visible: usize = 3, Whole(1, 8), Yes, Limits;
    /// How many of the newest lines of each terminal stay in memory.
    scrollback_lines: usize = 10_000, Whole(0, 1_000_000), NewTerminals, Saving;
    /// How many drawn letters are kept.
    letter_store_max: usize = 4_096, Whole(256, 65_536), No, Limits;
    /// The largest paste, and the most that may wait for a program that does not read.
    paste_max_bytes: usize = 16_777_216, Whole(1_024, 268_435_456), Yes, Shell;
    /// The longest mark a shell or an agent may send.
    mark_max_bytes: usize = 1_100, Whole(64, 4_096), No, Limits;
    /// The largest settings file.
    config_max_bytes: usize = 65_536, Whole(1_024, 1_048_576), No, Limits;
    /// How often the settings file is looked at while Draken is in front.
    config_check_secs: Duration = secs(1), Secs(1, 3_600), No, Limits;
    /// How long after the last key a changed look is written.
    look_save_ms: Duration = ms(500), Millis(0, 60_000), No, Limits;
    /// How many jobs may wait for a helper.
    helper_queue: usize = 8, Whole(1, 1_000), No, Limits;
    /// How long a helper may take.
    helper_timeout_secs: Duration = secs(3), Secs(1, 60), No, Limits;
    /// How many events of one terminal may wait for the window.
    events_max: usize = 256, Whole(16, 65_536), No, Limits;
    /// How long a stop may take.
    stop_secs: Duration = secs(2), Secs(1, 60), No, Limits;
    /// The size at which the log starts a new file.
    log_max_bytes: usize = 5_242_880, Whole(65_536, 1_073_741_824), No, Limits;
}

impl Config {
    /// Brings parameters that lean on each other into order.
    /// A palette other than Draken's own brings its letters and its background where the file names none.
    fn wear_palette(&mut self, named: &toml::Table) {
        if follows_letters(self.palette) {
            return;
        }
        let own = table(self.palette);
        if !named.contains_key(LETTERS) {
            self.letters = own.letters;
        }
        if !named.contains_key(BACKGROUND) {
            self.background = own.background;
        }
    }

    fn hold_together(&mut self) {
        self.size_max = self.size_max.max(self.size_min);
        self.font_size = self.font_size.clamp(self.size_min, self.size_max);
        self.frame_retry_max_secs = self.frame_retry_max_secs.max(self.frame_retry_secs);
    }
}

/// The folders of Draken, all under the operator's home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The operator's home, where a terminal started from the Dock begins.
    pub home: PathBuf,
    /// The settings file, the operator's.
    pub settings: PathBuf,
    /// What the keys changed, Draken's own.
    pub look: PathBuf,
    /// The folder of the zsh part, Draken's own.
    pub zsh: PathBuf,
    /// The log.
    pub log: PathBuf,
    /// The folder on whose disk the old lines lie, in files without a name.
    pub old_lines: PathBuf,
    /// The folder of what is remembered of the phone, Draken's own.
    pub phone: PathBuf,
}

impl Places {
    /// The folders under a home folder.
    #[must_use]
    pub fn under(home: PathBuf) -> Self {
        Self {
            settings: home.join(".config/draken/config.toml"),
            look: home.join(".config/draken/look.toml"),
            zsh: home.join("Library/Application Support/draken/zsh"),
            phone: home.join("Library/Application Support/draken/phone"),
            log: home.join("Library/Logs/draken/draken.log"),
            old_lines: home.join("Library/Caches/draken"),
            home,
        }
    }

    /// The folder a setting names, which may begin at home.
    #[must_use]
    pub fn folder(&self, named: &str) -> PathBuf {
        named
            .strip_prefix(HOME)
            .map_or_else(|| PathBuf::from(named), |rest| self.home.join(rest))
    }

    /// How a place is told to the operator: short, when it is under their home.
    #[must_use]
    pub fn said(&self, place: &Path) -> String {
        place.strip_prefix(&self.home).map_or_else(
            |_| place.display().to_string(),
            |rest| format!("{HOME}{}", rest.display()),
        )
    }
}

/// How a path that begins at home is written.
const HOME: &str = "~/";

/// The shell where neither the settings nor the environment name one.
pub const FALLBACK_SHELL: &str = "/bin/zsh";

/// Where the Mac keeps SF Mono, which it gives to its own terminal only.
pub const TERMINAL_FONTS: &str =
    "/System/Applications/Utilities/Terminal.app/Contents/Resources/Fonts";

/// The Mac's way to tell the date.
pub const DATE: &str = "/bin/date";

/// The program of the Mac that tells the address of an interface.
pub const ADDRESS_OF: &str = "/usr/sbin/ipconfig";

/// The program of the Mac that tells its name on the network.
pub const NAME_OF: &str = "/usr/sbin/scutil";

/// The Mac's way to tell how much of a disk is free.
pub const FREE: &str = "/bin/df";

/// The Mac's way to open a file in the operator's text editor.
pub const OPEN: &str = "/usr/bin/open";

/// The name of this program as it is seen: of its windows, its notices and what other programs are told. What is typed
/// and what lies on the disk has it in small letters.
pub const NAME: &str = "Draken";

/// The font when no other is named: every Mac has it.
pub const FALLBACK_FONT: &str = "Menlo";

/// The name macOS knows Draken by; `macos/Info.plist` holds the same.
pub const IDENTIFIER: &str = "local.draken";

/// The settings file Draken makes when there is none.
pub const EXAMPLE: &str = include_str!("../config.example.toml");

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Config, Vec<String>) {
        let (config, refused) = Config::read(&text.parse().unwrap());
        (
            config,
            refused.into_iter().map(|refusal| refusal.name).collect(),
        )
    }

    #[test]
    fn the_example_names_every_parameter_with_its_fallback() {
        let table: toml::Table = EXAMPLE.parse().unwrap();
        let (config, refused) = Config::read(&table);
        assert_eq!(refused, []);
        assert_eq!(config, Config::default());
        let missing: Vec<_> = Config::NAMES
            .iter()
            .filter(|name| !table.contains_key(**name))
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
        // And nothing else: what went with the monsters would be passed over without a word.
        let is_known = |name: &&String| Config::NAMES.contains(&name.as_str());
        let strangers: Vec<_> = table.keys().filter(|name| !is_known(name)).collect();
        assert!(strangers.is_empty(), "{strangers:?}");
        assert!(EXAMPLE.contains("palette = \"draken\""));
    }

    #[test]
    fn a_parameter_of_the_wrong_shape_runs_on_its_fallback_and_is_named() {
        for name in Config::NAMES {
            let (config, refused) = read(&format!("{name} = 1979-05-27"));
            assert_eq!(refused, [*name]);
            assert_eq!(config, Config::default(), "{name}");
        }
    }

    #[test]
    fn the_time_of_the_history_is_written_back_as_it_was_read() {
        let written = |config: &Config| {
            let mut entries = config.entries().into_iter();
            entries.find(|one| one.name == "history_ttl").unwrap().value
        };
        for (text, ttl) in [
            ("forever", Ttl::Forever),
            ("30 days", Ttl::Days(30)),
            ("1 day", Ttl::Days(1)),
            ("12 hours", Ttl::Hours(12)),
            ("1 hour", Ttl::Hours(1)),
        ] {
            let (config, refused) = read(&format!("history_ttl = \"{text}\""));
            assert_eq!(refused, Vec::<String>::new(), "{text}");
            assert_eq!(config.history_ttl, ttl);
            assert_eq!(written(&config), format!("\"{text}\""));
        }
        let fallback = Config::default();
        assert_eq!(fallback.history_ttl, Ttl::Forever, "nothing is deleted");
        assert_eq!(fallback.history_check_secs, secs(3_600));
        let (often, _) = read("history_check_secs = 60");
        assert_eq!(often.history_check_secs, secs(60));
        // Both wait for the next start, and the panel has them on the tab of the saving.
        for about in Config::about() {
            if about.name.starts_with("history_ttl") || about.name == "history_check_secs" {
                assert_eq!(
                    (about.live, about.tab),
                    (Live::No, Tab::Saving),
                    "{}",
                    about.name
                );
            }
        }
    }

    #[test]
    fn a_value_out_of_its_range_is_refused() {
        for wrong in [
            "rain = 1.5",
            "letters = \"green\"",
            "effects = \"loud\"",
            "stack_visible = 0",
            "glitch_ms = -1",
            "letter_colours = []",
            "font = \"\"",
            "fire_width = 13",
            "fire_width = -1",
            "new_look = \"other\"",
            "ask_save = \"yes\"",
            "click_through = \"yes\"",
            "save_folder = \"texts\"",
            "save_timeout_secs = 0",
            "history_max_bytes = -1",
            "history_max_bytes = \"much\"",
            "disk_free_min_bytes = -1",
            "mark_max_bytes = 1",
            "windows_max = 0",
            "windows_max = 65",
            "stack_max = 65",
            "drum_steps = 8",
            "drum_steps = -12",
            "drum_steps = 1.5",
            "drum_steps = \"small\"",
            "drum_opacity = -0.1",
            "drum_opacity = 1.01",
            "history_ttl = \"0 days\"",
            "history_ttl = \"-1 days\"",
            "history_ttl = 30",
            "history_ttl = \"days\"",
            "history_ttl = \"5 weeks\"",
            "history_ttl = \"3651 days\"",
            "history_ttl = \"87601 hours\"",
            "history_check_secs = 59",
            "history_check_secs = 86401",
        ] {
            let (config, refused) = read(wrong);
            assert_eq!(refused.len(), 1, "{wrong}");
            assert_eq!(config, Config::default(), "{wrong}");
        }
    }

    #[test]
    fn the_size_of_the_drum_may_lie_below_zero_and_is_written_as_it_is_read() {
        let (config, refused) = read("drum_steps = -11\ndrum_opacity = 0.0");
        assert_eq!(refused, [] as [&str; 0]);
        assert_eq!((config.drum_steps, config.drum_opacity), (-11, 0.0));
        let written = |name: &str| {
            let mut entries = config.entries().into_iter();
            entries.find(|one| one.name == name).unwrap().value
        };
        assert_eq!(written("drum_steps"), "-11");
        let (largest, _) = read("drum_steps = 7\ndrum_opacity = 1");
        assert_eq!((largest.drum_steps, largest.drum_opacity), (7, 1.0));
        let fallback = Config::default();
        assert_eq!((fallback.drum_steps, fallback.drum_opacity), (0, 0.69));
        let wants = Config::refusal("drum_steps", &toml::Value::Integer(8));
        assert_eq!(wants.as_deref(), Some("a whole number from -11 to 7"));
    }

    #[test]
    fn every_folder_bears_the_name_in_small_letters() {
        let places = Places::under(PathBuf::from("/home"));
        let shown = [
            &places.settings,
            &places.look,
            &places.zsh,
            &places.log,
            &places.old_lines,
            &places.folder(&Config::default().save_folder),
        ];
        assert_eq!(
            shown.map(|place| place.to_str().unwrap()),
            [
                "/home/.config/draken/config.toml",
                "/home/.config/draken/look.toml",
                "/home/Library/Application Support/draken/zsh",
                "/home/Library/Logs/draken/draken.log",
                "/home/Library/Caches/draken",
                "/home/draken",
            ]
        );
    }

    #[test]
    fn an_unknown_name_is_named_and_the_rest_is_read() {
        let (config, refused) = read("colour = \"red\"\nrain = 0.25");
        assert_eq!(refused, ["colour"]);
        assert!((config.rain - 0.25).abs() < 1e-6);
    }

    #[test]
    fn what_the_preview_page_copies_can_be_pasted() {
        let (config, refused) =
            read("[look]\nletters = \"#4fd8ff\"\nfont_size = 18\npalette = \"nord\"");
        assert_eq!(refused, Vec::<String>::new());
        assert_eq!(config.letters.code(), "#4fd8ff");
        assert!((config.font_size - 18.0).abs() < 1e-6);
        // The page itself: the lines it writes, and the same with what it starts with.
        let page = include_str!("../docs/look.html");
        let (_, written) = page.split_once("const conf=").unwrap();
        let named = written
            .lines()
            .skip(1)
            .map_while(|line| line.split_once(" = "));
        let names: Vec<&str> = named.map(|(name, _)| name).collect();
        let copied = [
            "letters",
            "letters_opacity",
            "background",
            "background_opacity",
            "font",
            "font_size",
            "effects",
            "rain",
        ];
        assert_eq!(names, copied);
        let start = "[look]\nletters = \"#00ff41\"\nletters_opacity = 1.00\nbackground = \"#000000\"\n\
                     background_opacity = 0.38\nfont = \"Menlo\"\nfont_size = 15\neffects = \"glow\"\nrain = 0.45";
        let (config, refused) = read(start);
        assert_eq!(refused, Vec::<String>::new());
        assert_eq!(config.letters.code(), "#00ff41");
        assert_eq!(config.font, "Menlo");
        for page in [
            page,
            include_str!("../docs/prompt.html"),
            include_str!("../docs/split.html"),
        ] {
            let small = page.to_lowercase();
            for gone in [
                "dragon",
                "skull",
                "shades",
                "fang",
                "slime",
                "stack_monsters",
                "monster_changes",
            ] {
                assert!(!small.contains(gone), "{gone}");
            }
        }
    }

    #[test]
    fn the_nine_palettes_are_read_and_written_by_their_names() {
        let names = [
            "draken",
            "solarized_dark",
            "solarized_light",
            "dracula",
            "nord",
            "gruvbox_dark",
            "one_dark",
            "tokyo_night",
            "monokai",
        ];
        for name in names {
            let (config, refused) = read(&format!("palette = \"{name}\""));
            assert_eq!(refused, Vec::<String>::new(), "{name}");
            let entries = config.entries();
            let written = entries.iter().find(|entry| entry.name == "palette");
            assert_eq!(written.unwrap().value, format!("\"{name}\""));
        }
        assert_eq!(Config::default().palette, Palette::Draken);
        // The name of before is read as draken; classic is no palette any more, and it is named as a wrong one is.
        let (config, refused) = read("palette = \"matrix\"");
        assert_eq!((config.palette, refused.len()), (Palette::Draken, 0));
        for gone in ["classic", "purple"] {
            let (config, refused) = read(&format!("palette = \"{gone}\"\nrain = 0.25"));
            assert_eq!(refused, ["palette"], "{gone}");
            assert_eq!(config.palette, Palette::Draken, "{gone}");
            assert!((config.rain - 0.25).abs() < 1e-6, "the rest is in force");
        }
        let about = Config::about();
        let wants = &about
            .iter()
            .find(|one| one.name == "palette")
            .unwrap()
            .wants;
        assert!(wants.ends_with("tokyo_night, monokai"), "{wants}");
    }

    #[test]
    fn a_palette_brings_its_letters_and_background_where_the_file_names_none() {
        let (config, _) = read("palette = \"dracula\"");
        let colours = [config.letters, config.background].map(Colour::code);
        assert_eq!(colours, ["#f8f8f2", "#282a36"]);
        let (config, _) = read("palette = \"dracula\"\n[look]\nletters = \"#00ff41\"");
        let colours = [config.letters, config.background].map(Colour::code);
        assert_eq!(colours, ["#00ff41", "#282a36"]);
        let (config, _) = read("background = \"#101010\"");
        let colours = [config.letters, config.background].map(Colour::code);
        assert_eq!(
            colours,
            ["#4fd8ff", "#101010"],
            "draken has those of the file"
        );
    }

    #[test]
    fn only_live_parameters_change_while_running() {
        let mut config = Config::default();
        let (new, _) = read("rain = 0.0\nstack_max = 2\nscrollback_lines = 5");
        assert_eq!(config.adopt(&new), ["stack_max"]);
        assert!(config.rain.abs() < 1e-6);
        assert_eq!((config.stack_max, config.scrollback_lines), (32, 5));
        assert_eq!(config.adopt(&new), ["stack_max"]);
    }

    #[test]
    fn sizes_that_contradict_each_other_are_brought_into_order() {
        let (config, _) = read("size_min = 20\nsize_max = 10\nfont_size = 5");
        assert_eq!(
            (config.size_min, config.size_max, config.font_size),
            (20.0, 20.0, 20.0)
        );
    }
}
