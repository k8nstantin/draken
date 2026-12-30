//! Control remotely in real windows, with phones that are real but for their glass: each has a key of its own, speaks TLS
//! with the copy over 127.0.0.1 and says what the app says. The last line of the menu, the code on the drum, two phones at
//! once in one terminal, what one types, a new terminal, the list of the phones, removing one, off and on. The part of
//! specs/qa.xml that was appended with issue 41 on 2026-12-30. script.rs runs it.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;

use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::{Value, json};

use super::called::{roots, shows};
use super::clusters::{ARROWS, WATCHED};
use super::drum_menu_look::{WAYS_RIGHT, all_texts, window_of_its_own};
use super::*;
use crate::air::ground::Ground;
use crate::air::identity::{CALLED, Identity};
use crate::air::mac_ground::MacGround;
use crate::commands::Command;
use crate::config::Places;
use crate::phone::face::Face;
use crate::phone::letters64;
use crate::phone::order::AirOrder;
use crate::phone::proof::{Purpose, Seal, signed};
use crate::sheet::Act;
use crate::turn::Shows;

const ESCAPE: (char, &str) = ('\u{1b}', "\u{1b}");
const UP: (char, &str) = (ARROWS[2].0, "");
/// The names that the two phones say. The log must not have them, see run.py.
const NAMES: [&str; 2] = ["Phone one", "Tablet two"];
/// What a phone shows of a terminal, and what the smaller of the two shows: columns and rows.
const SIZES: [[usize; 2]; 2] = [[39, 20], [30, 16]];
/// Longer than the drum flies in, spins once round and comes to rest, in seconds.
const SPUN: f64 = 12.0;

/// The letters of the codes that were shown, the last one last: what the camera of a phone would have read.
static CODES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A code is shown.
pub fn code_is_shown(letters: &str) {
    CODES.lock().unwrap().push(letters.to_owned());
}

fn last_code() -> Option<String> {
    CODES.lock().unwrap().last().cloned()
}

/// Where the code sends a phone, and the code itself.
fn read_code(letters: &str) -> (SocketAddr, String) {
    let parts: Vec<&str> = letters.rsplitn(6, ':').collect();
    let at = format!("{}:{}", parts[4], parts[3]).parse().unwrap();
    (at, parts[0].to_owned())
}

/// Whether something listens there.
fn listens(at: SocketAddr) -> bool {
    TcpStream::connect_timeout(&at, Duration::from_secs(2)).is_ok()
}

/// Whether nothing listens there any more, soon.
fn falls_silent(at: SocketAddr) -> bool {
    let end = Instant::now() + Duration::from_secs_f64(COMES);
    while listens(at) {
        if Instant::now() > end {
            return false;
        }
        nap(50);
    }
    true
}

/// A phone with its key, and its connection while it is in.
struct Phone {
    key: EcdsaKeyPair,
    name: &'static str,
    line: Option<StreamOwned<ClientConnection, TcpStream>>,
}

impl Phone {
    fn new(name: &'static str) -> Self {
        let (random, kind) = (SystemRandom::new(), &ECDSA_P256_SHA256_ASN1_SIGNING);
        let made = EcdsaKeyPair::generate_pkcs8(kind, &random).unwrap();
        let key = EcdsaKeyPair::from_pkcs8(kind, made.as_ref(), &random).unwrap();
        Self { key, name, line: None }
    }

    /// Connects to the Mac of this certificate and to no other, and answers what a signature has to hold.
    fn connects(&mut self, at: SocketAddr, mac: &Identity) -> Option<[u8; 32]> {
        #[allow(deprecated)]
        let speaks = rustls::crypto::ring::default_provider();
        let mut known = RootCertStore::empty();
        known.add(CertificateDer::from(mac.certificate.clone())).unwrap();
        let config = ClientConfig::builder_with_provider(Arc::new(speaks))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(known)
            .with_no_client_auth();
        let tls = ClientConnection::new(Arc::new(config), ServerName::try_from(CALLED).unwrap()).unwrap();
        let socket = TcpStream::connect_timeout(&at, Duration::from_secs(2)).ok()?;
        socket.set_read_timeout(Some(Duration::from_secs_f64(COMES))).unwrap();
        self.line = Some(StreamOwned::new(tls, socket));
        let hello = self.hears()?;
        letters64::read_as(hello["hello"]["random"].as_str()?)
    }

    fn signs(&self, purpose: Purpose, random: &[u8; 32], seal: &Seal) -> String {
        let made = self.key.sign(&SystemRandom::new(), &signed(purpose, random, seal));
        letters64::written(made.unwrap().as_ref())
    }

    /// Scans a code. Answers whether it is in.
    fn pairs(&mut self, letters: &str, mac: &Identity) -> bool {
        let (at, code) = read_code(letters);
        let Some(random) = self.connects(at, mac) else { return false };
        let sign = self.signs(Purpose::Pair, &random, &mac.seal());
        let key = letters64::written(self.key.public_key().as_ref());
        self.says(&json!({"pair": {"code": code, "key": key, "name": self.name, "sign": sign}}));
        self.hears().is_some_and(|answer| answer.get("in").is_some())
    }

    /// Comes in with its key alone.
    fn logs_in(&mut self, at: SocketAddr, mac: &Identity) -> bool {
        let Some(random) = self.connects(at, mac) else { return false };
        let sign = self.signs(Purpose::Login, &random, &mac.seal());
        self.says(&json!({"login": {"sign": sign}}));
        self.hears().is_some_and(|answer| answer.get("in").is_some())
    }

    fn says(&mut self, message: &Value) {
        let Some(line) = &mut self.line else { return };
        let body = message.to_string();
        let mut bytes = u32::try_from(body.len()).unwrap().to_be_bytes().to_vec();
        bytes.extend(body.as_bytes());
        // One that was thrown out hears so at its next read.
        let _gone = line.write_all(&bytes).and_then(|()| line.flush());
    }

    /// The next message; none when the connection has ended or nothing comes for long.
    fn hears(&mut self) -> Option<Value> {
        let line = self.line.as_mut()?;
        let mut head = [0; 4];
        line.read_exact(&mut head).ok()?;
        let mut body = vec![0; u32::from_be_bytes(head) as usize];
        line.read_exact(&mut body).ok()?;
        serde_json::from_slice(&body).ok()
    }

    /// Hears on until something is found in a message; what comes before it is passed over.
    fn finds<T>(&mut self, mut found: impl FnMut(&Value) -> Option<T>) -> Option<T> {
        let end = Instant::now() + Duration::from_secs_f64(COMES);
        while Instant::now() < end {
            let message = self.hears()?;
            if let Some(one) = found(&message) {
                return Some(one);
            }
        }
        None
    }

    /// Whether a row of the screen that is open on it comes to be just these letters.
    fn sees(&mut self, wanted: &str) -> bool {
        self.finds(|message| {
            let rows = message.get("screen")?.get("rows")?.as_array()?;
            let text = |row: &Value| -> Option<String> {
                let runs = row.get(1)?.as_array()?.iter();
                Some(runs.filter_map(|run| run["t"].as_str()).collect())
            };
            rows.iter().filter_map(text).any(|row| row.trim_end() == wanted).then_some(())
        })
        .is_some()
    }

    /// Whether the Mac still answers it.
    fn is_in(&mut self) -> bool {
        self.says(&json!("alive"));
        self.finds(|message| (*message == json!("alive")).then_some(())).is_some()
    }

    /// Whether the Mac has ended the connection, or does so soon.
    fn is_out(&mut self) -> bool {
        let began = Instant::now();
        while self.hears().is_some() {}
        // A connection that is silent and stays would have taken as long as a read may.
        began.elapsed() < Duration::from_secs_f64(COMES)
    }

    /// Types a line whose output does not stand in it.
    fn types(&mut self, t: u8, tag: &str) {
        self.says(&json!({"type": {"id": t, "text": format!("echo q$((40+2)){tag}")}}));
    }
}

/// The picture in the middle of the drum of Draken; none while it is not called.
fn in_the_middle(app: &App, w: usize) -> Option<Shows> {
    let drum = app.windows.desk(w)?.drum()?;
    drum.is_called().then(|| drum.chosen()).flatten()
}

fn is_called(app: &App, w: usize) -> bool {
    app.windows.desk(w).and_then(|desk| desk.drum()).is_some_and(|drum| drum.is_called())
}

/// The picture that is seen in the middle just now, also while the drum turns past it.
fn passes(app: &App, w: usize) -> Option<Shows> {
    let desk = app.windows.desk(w)?;
    let cards = desk.drum()?.cards(&desk.stage(), Instant::now());
    cards.last().map(|card| card.shows)
}

/// Whether the card in the middle of the drum has a code, and the drum rests.
fn shows_code(app: &App, w: usize) -> bool {
    let has_code = |desk: &crate::desk::Desk| matches!(desk.phone(), Face::Code(_) | Face::Hint(_));
    let rests = |desk: &crate::desk::Desk| desk.drum().is_some_and(|drum| !drum.moves(Instant::now()));
    in_the_middle(app, w) == Some(Shows::Phone) && app.windows.desk(w).is_some_and(|desk| has_code(desk) && rests(desk))
}

/// How many columns the program of a terminal has.
fn columns(app: &App, w: usize, t: u8) -> usize {
    app.windows.desk(w).and_then(|desk| desk.room(t)).map_or(0, |room| room.columns)
}

/// The window that has a terminal, displayed or not.
fn home_of(app: &App, t: u8) -> Option<usize> {
    let mut all = app.windows.order().into_iter();
    all.find(|w| app.windows.desk(*w).is_some_and(|desk| desk.numbers().contains(&t)))
}

fn on(t: usize) -> &'static str {
    NAMES[t]
}

impl Qa {
    /// Takes Control remotely from the menu of a terminal. Answers the code, how many pictures of the drum were in the
    /// middle on the way to it, and whether the card with it is there.
    fn asks_for_code(&mut self, w: usize, t: u8) -> (Option<String>, usize, bool) {
        let before = CODES.lock().unwrap().len();
        let opens = self.opens_menu(w, t);
        let clicked = self.clicks_line(w, Act::Command(Command::ControlRemotely));
        let (mut passed, end) = (Vec::new(), Instant::now() + Duration::from_secs_f64(SPUN));
        let mut is_there = false;
        while !is_there && Instant::now() < end {
            let (middle, there) = self.ask(move |app, _| (passes(app, w), shows_code(app, w)));
            passed.extend(middle.filter(|one| !passed.contains(one)));
            is_there = there;
        }
        nap(2 * WATCHED);
        let is_there = opens && clicked && self.until(SPUN, move |app| shows_code(app, w));
        let is_new = CODES.lock().unwrap().len() == before + 1;
        (last_code().filter(|_| is_new), passed.len(), is_there)
    }

    /// The texts of the list beside Control remotely, opened with the arrows: a move of the script reaches a window only
    /// while a button is down, and a click on that line brings a code. The menu stays open.
    fn list_of_phones(&mut self, w: usize, t: u8) -> Vec<String> {
        self.opens_menu(w, t);
        let had = self.ask(move |app, _| all_texts(app, w).len());
        self.keys(&[UP], NONE);
        nap(WATCHED);
        self.keys(&[(WAYS_RIGHT, "")], NONE);
        self.until(COMES, move |app| all_texts(app, w).iter().any(|text| text == "New code"));
        nap(WATCHED);
        let all = self.ask(move |app, _| all_texts(app, w));
        let begins = all.iter().position(|text| text == "New code").unwrap_or(had);
        all[begins.min(all.len())..].to_vec()
    }

    /// Takes a line of the list of the phones.
    fn orders(&mut self, w: usize, t: u8, order: AirOrder) -> bool {
        self.list_of_phones(w, t);
        self.clicks_line(w, Act::Command(Command::Wireless(order)))
    }
}

fn mac() -> Option<Identity> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    MacGround::new(Places::under(home).phone).identity().ok()?
}

/// The part, in a window of its own. It leaves no phone, no code and nothing that listens.
pub fn all(qa: &mut Qa) {
    let Some((w, main)) = window_of_its_own(qa) else {
        return;
    };
    let Some((first, mac)) = codes(qa, w, main) else {
        return;
    };
    let at = read_code(&first).0;
    let mut phones = NAMES.map(Phone::new);
    one_comes(qa, (w, main), &mut phones[0], (&first, &mac));
    if !another_comes(qa, (w, main), &mut phones, &mac) {
        return;
    }
    both_in_one(qa, (w, main), &mut phones);
    new_terminal(qa, w, &mut phones[1]);
    list_and_remove(qa, (w, main), &mut phones, at);
    off_and_on(qa, (w, main), &mut phones[1], (at, &mac));
    let codes: Vec<String> = CODES.lock().unwrap().iter().map(|one| read_code(one).1).collect();
    println!("expect codes {}", codes.join(","));
    println!("expect phones {}", NAMES.join(","));
}

/// The last line of the menu brings a code, a click beside the drum does nothing, Esc throws the code away, and the
/// next one is another one.
fn codes(qa: &mut Qa, w: usize, main: u8) -> Option<(String, Identity)> {
    let opens = qa.opens_menu(w, main);
    let last = qa.ask(move |app, _| all_texts(app, w).last().cloned());
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: Control remotely is the last line of the menu"),
        opens && last.as_deref() == Some("Control remotely"),
        last,
    );
    let port = qa.ask(move |app, _| app.windows.desk(w).unwrap().config().phone_port);
    let at: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    qa.check("before it is chosen for the first time nothing listens for a phone", !listens(at), at);
    let (first, passed, is_there) = qa.asks_for_code(w, main);
    qa.check(
        format!("window {w}: it calls the drum, which spins past its other pictures and rests on the card with the code"),
        first.is_some() && is_there && passed >= 3,
        (first.is_some(), passed, is_there),
    );
    let is_open = listens(at);
    qa.click_over(w, [20.0, 200.0]);
    nap(2 * WATCHED);
    let stays = qa.ask(move |app, _| shows_code(app, w));
    qa.check(
        format!("window {w}: it is listened for now, and a click beside the drum leaves the code there"),
        is_open && stays,
        (is_open, stays),
    );
    qa.keys(&[ESCAPE], NONE);
    let closed = qa.until(COMES, move |app| !is_called(app, w));
    let silent = falls_silent(at);
    qa.check(
        format!("window {w}: Esc closes it, and with no phone paired nothing listens any more"),
        closed && silent,
        (closed, silent),
    );
    nap(2 * WATCHED);
    let (second, _, is_there) = qa.asks_for_code(w, main);
    let codes = [&first, &second].map(|one| one.as_deref().map(|one| read_code(one).1));
    qa.check(
        format!("window {w}: the next time there is another code"),
        is_there && codes[1].is_some() && codes[0] != codes[1],
        (is_there, codes[1].is_some()),
    );
    let mac = mac();
    qa.check("the certificate of this Mac is kept in its folder", mac.is_some(), ());
    Some((second?, mac?))
}

/// The first drum that a phone hears of has the terminals: the app takes one with none, and with a clock that stands at
/// the beginning, for a Draken that was started anew, and forgets the terminal that is open and the words for it.
/// Answers the numbers of its terminals.
fn first_drum(qa: &mut Qa, phone: &mut Phone, when: &str) -> Option<Value> {
    let drum = phone.finds(|message| message.get("drum").cloned());
    let first = drum.as_ref().map(|drum| (drum["now_ms"].as_u64(), drum["all"].as_array().map(Vec::len)));
    let is_real = matches!(first, Some((Some(1..), Some(1..))));
    qa.check(format!("the first drum that {} is shown {when} has the terminals and the time", phone.name), is_real, first);
    drum.map(|drum| drum["all"].clone())
}

/// The first phone scans the code: it is in, the drum goes by itself, and it sees the terminals there are.
fn one_comes(qa: &mut Qa, (w, main): (usize, u8), phone: &mut Phone, (code, mac): (&str, &Identity)) {
    let is_in = phone.pairs(code, mac);
    let has_some = |all: &Value| all.as_array().is_some_and(|all| !all.is_empty());
    let first = first_drum(qa, phone, "after it scanned the code").filter(has_some);
    let all = first.or_else(|| {
        phone.finds(|message| message.get("drum")?.get("all").cloned().filter(has_some))
    });
    let real = json!(qa.ask(|app, _| roots(app)));
    let mut sorted: Vec<u64> = real.as_array().unwrap().iter().filter_map(Value::as_u64).collect();
    sorted.sort_unstable();
    qa.check(
        format!("{} scans the code, is in, and is shown each of the {} terminals", phone.name, sorted.len()),
        is_in && all.as_ref().is_some_and(|all| {
            let mut all: Vec<u64> = all.as_array().unwrap().iter().filter_map(Value::as_u64).collect();
            all.sort_unstable();
            all == sorted
        }),
        (is_in, &all, &real),
    );
    let goes = qa.until(COMES, move |app| !is_called(app, w) && shows(app, main) == Some(w));
    qa.check(format!("window {w}: the drum closes by itself, and {main} is there again"), goes, ());
    nap(2 * WATCHED);
    let wide = qa.ask(move |app, _| columns(app, w, main));
    phone.says(&json!({"open": {"id": main, "size": SIZES[0]}}));
    let narrow = qa.until(COMES, move |app| columns(app, w, main) == SIZES[0][0]);
    qa.check(
        format!("window {w}: {main} is open on the phone, and has its {} columns in place of {wide}", SIZES[0][0]),
        narrow && wide > SIZES[0][0],
        (narrow, wide, qa.ask(move |app, _| columns(app, w, main))),
    );
    phone.types(main, "fromphone");
    let on_phone = phone.sees("q42fromphone");
    let on_mac = qa.stands(w, main, "q42fromphone");
    qa.check(
        format!("window {w}: a line typed on the phone runs in {main}, and its output stands on the Mac and on the phone"),
        on_phone && on_mac,
        (on_phone, on_mac),
    );
    qa.knows_size(&format!("window {w}: the shell of {main} knows the size of the phone"), w);
}

/// A second one comes by a code of its own, and the first one stays.
fn another_comes(qa: &mut Qa, (w, main): (usize, u8), phones: &mut [Phone; 2], mac: &Identity) -> bool {
    let (code, _, is_there) = qa.asks_for_code(w, main);
    let [one, two] = phones;
    let is_in = code.as_deref().is_some_and(|code| two.pairs(code, mac));
    let stays = one.is_in();
    qa.check(
        format!("{} comes in by a code of its own, and {} stays in", two.name, one.name),
        is_there && is_in && stays,
        (is_there, is_in, stays),
    );
    let goes = qa.until(COMES, move |app| !is_called(app, w));
    qa.check(format!("window {w}: the drum closes by itself again"), goes, ());
    nap(2 * WATCHED);
    is_in && stays
}

/// Both in the same terminal: it takes the smaller size, both see what one types, and it gets its place back.
fn both_in_one(qa: &mut Qa, (w, main): (usize, u8), phones: &mut [Phone; 2]) {
    let [one, two] = phones;
    two.says(&json!({"open": {"id": main, "size": SIZES[1]}}));
    let smaller = qa.until(COMES, move |app| columns(app, w, main) == SIZES[1][0]);
    qa.check(
        format!("window {w}: open on both, {main} has the {} columns of the smaller one", SIZES[1][0]),
        smaller,
        qa.ask(move |app, _| columns(app, w, main)),
    );
    two.types(main, "tothetwo");
    let seen = (one.sees("q42tothetwo"), two.sees("q42tothetwo"), qa.stands(w, main, "q42tothetwo"));
    qa.check(
        format!("window {w}: what one types, both see, and the Mac too"),
        seen == (true, true, true),
        seen,
    );
    qa.types(&format!("window {w}: and what is typed on the Mac goes to {main} as before"), w, main, "onthemac");
    let seen = (one.sees("q42onthemac"), two.sees("q42onthemac"));
    qa.check(format!("window {w}: both phones see that"), seen == (true, true), seen);
    one.says(&json!("leave"));
    two.says(&json!("leave"));
    let back = qa.until(COMES, move |app| columns(app, w, main) > SIZES[0][0]);
    qa.check(
        format!("window {w}: when both have left it, {main} is as wide as its place again"),
        back,
        qa.ask(move |app, _| columns(app, w, main)),
    );
    qa.knows_size(&format!("window {w}: and its shell knows that"), w);
}

/// A terminal made on the phone runs and is in the list, and nothing changes in front.
fn new_terminal(qa: &mut Qa, w: usize, phone: &mut Phone) {
    let before = qa.ask(|app, _| (roots(app), app.windows.order()));
    phone.says(&json!({"new": SIZES[1]}));
    let new = phone.finds(|message| message.get("said")?.get("new")?.as_u64());
    let Some(new) = new.and_then(|new| u8::try_from(new).ok()) else {
        return qa.check("the phone makes a new terminal", false, new);
    };
    let (now, order, shown) = qa.ask(move |app, _| (roots(app), app.windows.order(), shows(app, new)));
    qa.check(
        format!("the phone makes terminal {new}: it is in the list, no window displays it, and the same one is in front"),
        now.len() == before.0.len() + 1 && now.contains(&new) && order == before.1 && shown.is_none(),
        (&now, &order, shown),
    );
    let Some(home) = qa.ask(move |app, _| home_of(app, new)) else {
        return qa.check(format!("a window keeps {new}"), false, ());
    };
    // Its own text, by which the saved files are told apart: see run.py.
    phone.types(new, &format!("w{home}t{new}e"));
    let want: &'static str = format!("q42w{home}t{new}e").leak();
    let seen = (phone.sees(want), qa.stands(home, new, want));
    qa.check(format!("a line typed on the phone runs in {new}, out of sight"), seen == (true, true), seen);
    phone.says(&json!("leave"));
    nap(2 * WATCHED);
    qa.bring(w);
}

/// The list beside the line has each by its name; one is removed, and the other one stays.
fn list_and_remove(qa: &mut Qa, (w, main): (usize, u8), phones: &mut [Phone; 2], at: SocketAddr) {
    let list = qa.list_of_phones(w, main);
    let [first, second] = [on(0), on(1)].map(|name| format!("Remove {name}"));
    let wanted = ["New code", "Turn off", &first, "connected", &second, "connected", "Remove all"];
    qa.check(
        format!("window {w}: beside Control remotely are New code, Turn off, each phone by its name, and Remove all"),
        list == wanted,
        &list,
    );
    let took = qa.clicks_line(w, Act::Command(Command::Wireless(AirOrder::Remove(1))));
    let (out, stays) = (phones[0].is_out(), phones[1].is_in());
    let back = mac().is_some_and(|mac| phones[0].logs_in(at, &mac));
    qa.check(
        format!("{} is removed by its name: it is out and does not come in again, and {} stays in", on(0), on(1)),
        took && out && stays && !back,
        (took, out, stays, back),
    );
    let list = qa.list_of_phones(w, main);
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: the list has the other one alone"),
        list == ["New code", "Turn off", &second, "connected"],
        &list,
    );
}

/// Turned off nothing listens, turned on again the phone comes in with its key alone, and with the last one removed
/// nothing listens and nothing is kept.
fn off_and_on(qa: &mut Qa, (w, main): (usize, u8), phone: &mut Phone, (at, mac_was): (SocketAddr, &Identity)) {
    let took = qa.orders(w, main, AirOrder::Off);
    let (out, silent) = (phone.is_out(), falls_silent(at));
    qa.check(
        format!("window {w}: Turn off puts the phone out, and nothing listens"),
        took && out && silent,
        (took, out, silent),
    );
    let took = qa.orders(w, main, AirOrder::On);
    let end = Instant::now() + Duration::from_secs_f64(COMES);
    let mut back = false;
    while !back && Instant::now() < end {
        back = phone.logs_in(at, mac_was);
        nap(50);
    }
    qa.check(
        format!("window {w}: Turn on lets {} in again with its key alone, without a code", phone.name),
        took && back,
        (took, back),
    );
    first_drum(qa, phone, "after wireless was off and on");
    let took = qa.orders(w, main, AirOrder::Remove(2));
    let (out, silent) = (phone.is_out(), falls_silent(at));
    let kept = mac().is_some();
    let list = {
        qa.opens_menu(w, main);
        let all = qa.ask(move |app, _| all_texts(app, w));
        qa.closes_menu(w);
        all
    };
    qa.check(
        format!("window {w}: with the last one removed it is out, nothing listens, the key of the Mac is deleted, and the menu is as before"),
        took && out && silent && !kept && list.last().is_some_and(|last| last == "Control remotely"),
        (took, out, silent, kept, list.last()),
    );
}
