//! The talk with a phone as it is, over 127.0.0.1, on a made-up ground and with a made-up phone that speaks TLS.

use std::any::Any;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::{Value, json};

use draken::air::Talk;
use draken::air::ground::{Ground, Kept};
use draken::air::identity::{CALLED, Identity};
use draken::error::Error;
use draken::outside::{Air, AirLimits, AirNews};
use draken::phone::card::{Card, Part, State, What};
use draken::phone::does::{Does, Said};
use draken::phone::gate::PhoneId;
use draken::phone::letters64;
use draken::phone::order::AirOrder;
use draken::phone::proof::{PhoneKey, Purpose, Seal, signed};
use draken::phone::rows::{Run, Shown};
use draken::phone::told;
use draken::phone::words::Drum;

/// Longer than anything here takes, also on a busy Mac.
const PATIENCE: Duration = Duration::from_secs(20); // constant: see above

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The key of a phone of the tests: it signs without a finger.
struct Signer(EcdsaKeyPair);

impl Signer {
    fn new() -> Self {
        let (random, kind) = (SystemRandom::new(), &ECDSA_P256_SHA256_ASN1_SIGNING);
        let made = EcdsaKeyPair::generate_pkcs8(kind, &random).unwrap();
        Self(EcdsaKeyPair::from_pkcs8(kind, made.as_ref(), &random).unwrap())
    }

    fn key(&self) -> String {
        letters64::written(self.0.public_key().as_ref())
    }

    fn sign(&self, purpose: Purpose, random: &[u8; 32], seal: &Seal) -> String {
        let signed = signed(purpose, random, seal);
        let made = self.0.sign(&SystemRandom::new(), &signed).unwrap();
        letters64::written(made.as_ref())
    }
}

#[derive(Default)]
struct Told {
    kept: Kept,
    identity: Option<Identity>,
}

/// A Mac of the tests.
struct Made {
    told: Mutex<Told>,
    has_wifi: AtomicBool,
    cannot_write: AtomicBool,
    looks: AtomicUsize,
    count: AtomicUsize,
    /// How many keep it quick now.
    quick: Arc<()>,
}

impl Made {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            told: Mutex::default(),
            has_wifi: AtomicBool::new(true),
            cannot_write: AtomicBool::new(false),
            looks: AtomicUsize::new(0),
            count: AtomicUsize::new(1),
            quick: Arc::new(()),
        })
    }

    fn is_quick(&self) -> bool {
        Arc::strong_count(&self.quick) > 1
    }

    fn may_write(&self) -> Result<(), Error> {
        if self.cannot_write.load(Ordering::SeqCst) {
            return Err(Error::Late { what: "the disk" });
        }
        Ok(())
    }
}

impl Ground for Made {
    fn address(&self, _interface: &str, _limit: Duration) -> Result<Ipv4Addr, Error> {
        self.looks.fetch_add(1, Ordering::SeqCst);
        if self.has_wifi.load(Ordering::SeqCst) {
            return Ok(Ipv4Addr::LOCALHOST);
        }
        Err(Error::Late { what: "the Wi-Fi" })
    }

    fn name(&self, _limit: Duration) -> Result<String, Error> {
        Ok("mac.local".to_owned())
    }

    fn kept(&self) -> Result<Kept, Error> {
        Ok(lock(&self.told).kept.clone())
    }

    fn keep(&self, kept: &Kept) -> Result<(), Error> {
        self.may_write()?;
        lock(&self.told).kept = kept.clone();
        Ok(())
    }

    fn identity(&self) -> Result<Option<Identity>, Error> {
        Ok(lock(&self.told).identity.clone())
    }

    fn keep_identity(&self, identity: &Identity) -> Result<(), Error> {
        self.may_write()?;
        lock(&self.told).identity = Some(identity.clone());
        Ok(())
    }

    fn forget(&self) -> Result<(), Error> {
        *lock(&self.told) = Told::default();
        Ok(())
    }

    fn random(&self, into: &mut [u8]) -> Result<(), Error> {
        let count = self.count.fetch_add(1, Ordering::SeqCst);
        into.fill(u8::try_from(count % 250).unwrap());
        Ok(())
    }

    fn stays_quick(&self) -> Box<dyn Any> {
        Box::new(Arc::clone(&self.quick))
    }
}

/// Lets the threads of the talk go on.
fn rests(long: Duration) {
    // real-time: real threads and sockets are tried here, and none of them can be given a time
    std::thread::sleep(long);
}

const fn millis(count: u64) -> Duration {
    Duration::from_millis(count)
}

fn limits() -> AirLimits {
    AirLimits {
        port: 0,
        interface: "en0".to_owned(),
        address: String::new(),
        page: "https://example.com/phone/".to_owned(),
        code: PATIENCE,
        finger: PATIENCE,
        alive: PATIENCE,
        quiet: PATIENCE,
        send: PATIENCE,
        doors: 4,
        most: 3,
        message_max_bytes: 65_536,
        look: PATIENCE,
        look_max: PATIENCE,
        refuse_max: millis(1),
    }
}

/// A Mac with its talk, and what it told.
struct Mac {
    ground: Arc<Made>,
    talk: Talk,
}

impl Mac {
    fn start(ground: &Arc<Made>, limits: AirLimits, first: AirOrder) -> Self {
        let on = Arc::clone(ground);
        Self {
            ground: Arc::clone(ground),
            talk: Talk::start(on, limits, first, Arc::new(|| {})),
        }
    }

    /// Waits for news that this finds something in; what comes before it is passed over.
    fn hears<T>(&mut self, finds: impl Fn(AirNews) -> Option<T>) -> T {
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            match self.talk.next() {
                Some(news) => {
                    if let Some(found) = finds(news) {
                        return found;
                    }
                }
                None => rests(millis(1)),
            }
        }
        panic!("it never came");
    }

    fn hears_of(&mut self, wanted: &AirNews) {
        self.hears(|news| (news == *wanted).then_some(()));
    }

    /// The letters of the code that is shown.
    fn code(&mut self) -> Scanned {
        let letters = self.hears(|news| match news {
            AirNews::Code(letters) => Some(letters.0),
            AirNews::Kept { .. }
            | AirNews::Paired { .. }
            | AirNews::CodeOver
            | AirNews::Listens
            | AirNews::Fails(_)
            | AirNews::Trouble(_)
            | AirNews::Full(_)
            | AirNews::In(_)
            | AirNews::Out(_)
            | AirNews::Does(..) => None,
        });
        let mac = lock(&self.ground.told).identity.clone();
        Scanned::read(&letters, mac.unwrap())
    }

    fn ends(&self) {
        let until = Instant::now() + PATIENCE;
        while !self.talk.stopped() {
            assert!(Instant::now() < until, "it does not end");
            rests(millis(1));
        }
    }
}

/// What a phone reads from the QR code.
#[derive(Clone)]
struct Scanned {
    at: SocketAddr,
    mac: Identity,
    seal: Seal,
    code: String,
}

impl Scanned {
    fn read(letters: &str, mac: Identity) -> Self {
        let parts: Vec<&str> = letters.rsplitn(6, ':').collect();
        let [code, seal, name, port, address, begins] = parts[..] else {
            panic!("other parts: {letters}");
        };
        assert_eq!(
            (begins, name),
            ("https://example.com/phone/#1", "mac.local")
        );
        assert_eq!(letters64::read_as(seal), Some(mac.seal()));
        Self {
            at: format!("{address}:{port}").parse().unwrap(),
            seal: mac.seal(),
            mac,
            code: code.to_owned(),
        }
    }
}

#[expect(deprecated, reason = "see `Identity::speaks`")]
fn provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// A phone on its connection.
struct Phone {
    line: StreamOwned<ClientConnection, TcpStream>,
    random: [u8; 32],
}

impl Phone {
    /// Connects to a Mac that is known by this, and hears the first word.
    fn connect(at: SocketAddr, mac: &Identity) -> std::io::Result<Self> {
        let mut known = RootCertStore::empty();
        known
            .add(CertificateDer::from(mac.certificate.clone()))
            .unwrap();
        let config = ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(known)
            .with_no_client_auth();
        let name = ServerName::try_from(CALLED).unwrap();
        let tls = ClientConnection::new(Arc::new(config), name).unwrap();
        let socket = TcpStream::connect_timeout(&at, PATIENCE)?;
        socket.set_read_timeout(Some(PATIENCE))?;
        let mut phone = Self {
            line: StreamOwned::new(tls, socket),
            random: [0; 32],
        };
        let hello = phone.hear()?;
        assert_eq!(hello["hello"]["version"], 1);
        let random = hello["hello"]["random"].as_str().unwrap();
        phone.random = letters64::read_as(random).unwrap();
        Ok(phone)
    }

    fn hear(&mut self) -> std::io::Result<Value> {
        let mut head = [0; 4];
        self.line.read_exact(&mut head)?;
        let mut body = vec![0; u32::from_be_bytes(head) as usize];
        self.line.read_exact(&mut body)?;
        Ok(serde_json::from_slice(&body).unwrap())
    }

    /// The next message of this kind; what comes before it is passed over.
    fn hears_of(&mut self, kind: &str) -> Value {
        loop {
            let message = self.hear().unwrap();
            if let Some(found) = message.get(kind) {
                return found.clone();
            }
        }
    }

    fn say(&mut self, message: &Value) {
        let body = message.to_string();
        let head = u32::try_from(body.len()).unwrap().to_be_bytes();
        self.line.write_all(&head).unwrap();
        self.line.write_all(body.as_bytes()).unwrap();
        self.line.flush().unwrap();
    }

    /// Whether this Mac has ended the connection.
    fn is_ended(&mut self) -> bool {
        match self.hear() {
            Ok(_) => false,
            Err(error) => !matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
        }
    }

    fn pair(&mut self, signer: &Signer, scanned: &Scanned) -> Value {
        let sign = signer.sign(Purpose::Pair, &self.random, &scanned.seal);
        let (code, key) = (&scanned.code, signer.key());
        self.say(&json!({"pair": {"code": code, "key": key, "name": "A phone", "sign": sign}}));
        self.hear().unwrap()
    }

    fn login(&mut self, signer: &Signer, seal: &Seal) -> Value {
        let sign = signer.sign(Purpose::Login, &self.random, seal);
        self.say(&json!({"login": {"sign": sign}}));
        self.hear().unwrap()
    }
}

fn is_in(answer: &Value) {
    assert_eq!(*answer, json!({"in": {"alive_secs": PATIENCE.as_secs()}}));
}

/// The news of a phone that was paired, or that has used the code.
fn news(id: PhoneId, name: &str) -> AirNews {
    let name = name.to_owned();
    AirNews::Paired { id, name }
}

/// The news of what is kept: these phones, all of them called the same by themselves.
fn kept(phones: &[(PhoneId, &str)], is_on: bool) -> AirNews {
    let phones = phones.iter().map(|(id, name)| (*id, (*name).to_owned()));
    AirNews::Kept {
        phones: phones.collect(),
        is_on,
    }
}

fn drum(said: &str) -> Drum {
    Drum {
        now_ms: 1,
        phrase: "a phrase",
        cards: vec![Card {
            id: 1,
            name: "search".to_owned(),
            parts: vec![Part {
                id: 1,
                name: "search".to_owned(),
                state: State::Asks,
                since_ms: 0,
                is_virtual: false,
                what: What::Agent,
                is_whole: false,
                ask: None,
            }],
            said: said.to_owned(),
            last: Vec::new(),
        }],
    }
}

/// A Mac that is paired with a phone, which is in.
fn paired(limits: AirLimits) -> (Mac, Signer, Scanned, Phone) {
    let mut mac = Mac::start(&Made::new(), limits, AirOrder::Code);
    let (scanned, signer) = (mac.code(), Signer::new());
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    is_in(&phone.pair(&signer, &scanned));
    mac.hears_of(&AirNews::In(1));
    (mac, signer, scanned, phone)
}

#[test]
fn a_phone_is_paired_sees_the_drum_and_what_is_new_on_it() {
    let mut mac = Mac::start(&Made::new(), limits(), AirOrder::Code);
    mac.hears_of(&kept(&[], false));
    mac.hears_of(&AirNews::Listens);
    let scanned = mac.code();
    mac.talk.show(drum("one"));
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    is_in(&phone.pair(&Signer::new(), &scanned));
    mac.hears_of(&news(1, "A phone"));
    mac.hears_of(&AirNews::In(1));
    let first = phone.hear().unwrap();
    assert_eq!(first["drum"]["all"], json!([1]));
    assert_eq!(first["drum"]["cards"][0]["said"], "one");
    assert_eq!(first["drum"]["cards"][0]["parts"][0]["state"], "asks");
    mac.talk.show(drum("one"));
    mac.talk.show(drum("two"));
    assert_eq!(phone.hear().unwrap()["drum"]["cards"][0]["said"], "two");
    phone.say(&json!("alive"));
    assert_eq!(phone.hear().unwrap(), json!("alive"));
    let kept = mac.ground.kept().unwrap();
    assert!(kept.is_on && kept.phones.len() == 1);
    drop(phone);
    mac.hears_of(&AirNews::Out(1));
}

#[test]
fn a_phone_hears_of_no_drum_before_there_is_one() {
    // As after Turn off and Turn on: the talk is new, and the windows have not shown it a drum yet.
    let (mut mac, _, _, mut phone) = paired(limits());
    phone.say(&json!("alive"));
    assert_eq!(phone.hear().unwrap(), json!("alive"));
    mac.talk.show(drum("one"));
    let first = phone.hear().unwrap();
    assert_eq!(first["drum"]["all"], json!([1]));
    assert_eq!(first["drum"]["now_ms"], 1);
}

/// A screen with this one row.
fn screen(text: &str) -> Shown {
    let run = Run {
        text: text.to_owned(),
        ink: None,
        paper: None,
        style: 0,
    };
    Shown {
        id: 1,
        columns: 39,
        rows: vec![vec![run], Vec::new()],
        cursor: Some([1, 0]),
        back: 0,
        ink: 1,
        paper: 0,
    }
}

#[test]
fn what_a_phone_wants_is_heard_and_what_it_sees_is_the_newest() {
    let (mut mac, _, _, mut phone) = paired(limits());
    phone.say(&json!({"open": {"id": 1, "size": [39, 40]}}));
    let open = Does::Open {
        id: 1,
        size: [39, 40],
    };
    mac.hears_of(&AirNews::Does(1, open));
    mac.talk.show_screen(1, Some(screen("one")));
    let first = phone.hears_of("screen");
    assert_eq!(first["is_whole"], json!(true));
    assert_eq!(first["rows"], json!([[0, [{"t": "one"}]], [1, []]]));
    assert_eq!(first["cursor"], json!([1, 0]));
    mac.talk.show_screen(1, Some(screen("two")));
    let second = phone.hears_of("screen");
    assert_eq!(second["rows"], json!([[0, [{"t": "two"}]]]));
    mac.talk.say(1, Said::NotSent(1));
    assert_eq!(phone.hears_of("said"), json!({"not_sent": 1}));
    // The same screen again is nothing new, and after another one was open it is whole.
    mac.talk.show_screen(1, Some(screen("two")));
    mac.talk.show_screen(1, None);
    mac.talk.say(1, Said::New(2));
    assert_eq!(phone.hears_of("said"), json!({"new": 2}));
    mac.talk.show_screen(1, Some(screen("two")));
    assert_eq!(phone.hears_of("screen")["is_whole"], json!(true));
}

#[test]
fn a_stranger_has_no_hand_in_a_terminal() {
    let mut mac = Mac::start(&Made::new(), limits(), AirOrder::Code);
    let scanned = mac.code();
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    phone.say(&json!({"type": {"id": 1, "text": "rm"}}));
    assert_eq!(phone.hear().unwrap(), json!("no"));
    assert!(phone.is_ended());
    let heard = std::iter::from_fn(|| mac.talk.next());
    assert!(
        !heard
            .into_iter()
            .any(|news| matches!(news, AirNews::Does(..)))
    );
}

#[test]
fn a_phone_comes_back_with_its_key_as_often_as_it_likes() {
    let (mut mac, signer, scanned, phone) = paired(limits());
    drop(phone);
    mac.hears_of(&AirNews::Out(1));
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    is_in(&phone.login(&signer, &scanned.seal));
    mac.hears_of(&AirNews::In(1));
    // What was signed for the connection before is of no use on another one.
    let old = signer.sign(Purpose::Login, &phone.random, &scanned.seal);
    let mut other = Phone::connect(scanned.at, &scanned.mac).unwrap();
    other.say(&json!({"login": {"sign": old}}));
    assert_eq!(other.hear().unwrap(), json!("no"));
    assert!(other.is_ended());
    rests(millis(5));
    // The phone comes in a second time: the connection before it ends.
    let mut again = Phone::connect(scanned.at, &scanned.mac).unwrap();
    is_in(&again.login(&signer, &scanned.seal));
    while !phone.is_ended() {}
    again.say(&json!("alive"));
    while again.hear().unwrap() != json!("alive") {}
}

/// One more phone, with a new code.
fn one_more(mac: &mut Mac, wanted: (PhoneId, &str)) -> (Signer, Phone) {
    mac.talk.order(AirOrder::Code);
    let (scanned, signer) = (mac.code(), Signer::new());
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    is_in(&phone.pair(&signer, &scanned));
    mac.hears_of(&news(wanted.0, wanted.1));
    mac.hears_of(&AirNews::In(wanted.0));
    (signer, phone)
}

/// Whether a phone that is in is heard, and hears.
fn is_there(phone: &mut Phone) {
    phone.say(&json!("alive"));
    while phone.hear().unwrap() != json!("alive") {}
}

#[test]
fn many_phones_are_in_at_once_and_each_sees_its_own_screen() {
    let (mut mac, first, scanned, mut phone) = paired(limits());
    // With a code that is none nobody comes in, and the first one stays.
    mac.talk.order(AirOrder::Code);
    let wrong = Scanned {
        code: "x".to_owned(),
        ..mac.code()
    };
    let mut stranger = Phone::connect(wrong.at, &wrong.mac).unwrap();
    assert_eq!(stranger.pair(&Signer::new(), &wrong), json!("no"));
    rests(millis(5));
    let (second, mut tablet) = one_more(&mut mac, (2, "A phone 2"));
    let (third, mut other) = one_more(&mut mac, (3, "A phone 3"));
    for one in [&mut phone, &mut tablet, &mut other] {
        is_there(one);
    }
    mac.talk.show(drum("for all"));
    for one in [&mut phone, &mut tablet, &mut other] {
        let mut said = String::new();
        while said != "for all" {
            let cards = one.hears_of("drum")["cards"].clone();
            said = cards[0]["said"].as_str().unwrap_or_default().to_owned();
        }
    }
    // What one sees, is told and wants is its own.
    mac.talk.show_screen(1, Some(screen("one")));
    mac.talk.show_screen(2, Some(screen("two")));
    mac.talk.say(3, Said::New(4));
    assert_eq!(phone.hear().unwrap()["screen"]["rows"][0][1][0]["t"], "one");
    assert_eq!(
        tablet.hear().unwrap()["screen"]["rows"][0][1][0]["t"],
        "two"
    );
    assert_eq!(other.hear().unwrap(), json!({"said": {"new": 4}}));
    tablet.say(&json!("leave"));
    mac.hears_of(&AirNews::Does(2, Does::Leave));
    // As many as may be: there is no code for one more.
    mac.talk.order(AirOrder::Code);
    mac.hears_of(&AirNews::Full(3));
    // After a restart all of them come in.
    mac.talk.stop();
    mac.ends();
    let ground = Arc::clone(&mac.ground);
    let port = free_port();
    let mut mac = Mac::start(&ground, AirLimits { port, ..limits() }, AirOrder::AsKept);
    mac.hears_of(&AirNews::Listens);
    let at = (Ipv4Addr::LOCALHOST, port).into();
    let mut lines = Vec::new();
    for (id, signer) in [(1, &first), (2, &second), (3, &third)] {
        let mut one = Phone::connect(at, &scanned.mac).unwrap();
        is_in(&one.login(signer, &scanned.seal));
        mac.hears_of(&AirNews::In(id));
        lines.push(one);
    }
    lines.iter_mut().for_each(is_there);
}

#[test]
fn removing_one_of_many_ends_that_one_alone() {
    let (mut mac, first, scanned, mut phone) = paired(limits());
    let (second, mut tablet) = one_more(&mut mac, (2, "A phone 2"));
    mac.talk.order(AirOrder::Remove(1));
    while !phone.is_ended() {}
    mac.hears_of(&kept(&[(2, "A phone 2")], true));
    is_there(&mut tablet);
    let mut old = Phone::connect(scanned.at, &scanned.mac).unwrap();
    assert_eq!(old.login(&first, &scanned.seal), json!("no"));
    rests(millis(5));
    // The other one leaves and comes back, and what is written down is it alone.
    drop(tablet);
    mac.hears_of(&AirNews::Out(2));
    let mut tablet = Phone::connect(scanned.at, &scanned.mac).unwrap();
    is_in(&tablet.login(&second, &scanned.seal));
    let kept = mac.ground.kept().unwrap();
    let keys: Vec<PhoneKey> = kept.phones.into_iter().map(|phone| phone.key).collect();
    assert_eq!(keys, [PhoneKey::read(&second.key()).unwrap()]);
    assert!(mac.ground.identity().unwrap().is_some());
    // One that cannot be deleted from the disk is let in no more all the same.
    let (third, mut other) = one_more(&mut mac, (3, "A phone"));
    mac.ground.cannot_write.store(true, Ordering::SeqCst);
    mac.talk.order(AirOrder::Remove(3));
    while !other.is_ended() {}
    mac.hears(|news| matches!(news, AirNews::Trouble(_)).then_some(()));
    let mut other = Phone::connect(scanned.at, &scanned.mac).unwrap();
    assert_eq!(other.login(&third, &scanned.seal), json!("no"));
    // All at once: nothing of any is left.
    mac.talk.order(AirOrder::RemoveAll);
    while !tablet.is_ended() {}
    mac.ends();
    assert_eq!(mac.ground.kept().unwrap(), Kept::default());
    assert_eq!(mac.ground.identity().unwrap(), None);
}

#[test]
fn the_paired_phone_that_scans_a_code_uses_it_and_wireless_is_on() {
    let (mut mac, signer, _, phone) = paired(limits());
    drop(phone);
    mac.talk.order(AirOrder::Off);
    mac.ends();
    let ground = Arc::clone(&mac.ground);
    let mut mac = Mac::start(&ground, limits(), AirOrder::Code);
    let scanned = mac.code();
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    let sign = signer.sign(Purpose::Login, &phone.random, &scanned.seal);
    phone.say(&json!({"login": {"sign": sign, "code": scanned.code}}));
    is_in(&phone.hear().unwrap());
    mac.hears_of(&news(1, "A phone"));
    assert!(ground.kept().unwrap().is_on);
    // Nobody can use it any more, and it is listened on when the drum with the code closes.
    let mut other = Phone::connect(scanned.at, &scanned.mac).unwrap();
    assert_eq!(other.pair(&Signer::new(), &scanned), json!("no"));
    mac.talk.order(AirOrder::NoCode);
    rests(millis(20));
    phone.say(&json!("alive"));
    while phone.hear().unwrap() != json!("alive") {}
    assert!(!mac.talk.stopped());
}

#[test]
fn after_a_restart_it_listens_for_the_phone_when_wireless_was_on() {
    let (mut mac, signer, scanned, phone) = paired(limits());
    mac.talk.stop();
    mac.ends();
    drop(phone);
    let ground = Arc::clone(&mac.ground);
    let mut mac = Mac::start(&ground, limits(), AirOrder::AsKept);
    mac.hears_of(&AirNews::Listens);
    mac.talk.order(AirOrder::Off);
    mac.hears_of(&kept(&[(1, "A phone")], false));
    mac.ends();
    let looks = ground.looks.load(Ordering::SeqCst);
    let mut mac = Mac::start(&ground, limits(), AirOrder::AsKept);
    mac.ends();
    mac.hears_of(&kept(&[(1, "A phone")], false));
    assert_eq!(mac.talk.next(), None);
    assert_eq!(
        ground.looks.load(Ordering::SeqCst),
        looks,
        "it does not look"
    );
    // On again, at a port that is written down, with the certificate of before.
    let port = free_port();
    let mut mac = Mac::start(&ground, AirLimits { port, ..limits() }, AirOrder::On);
    mac.hears_of(&AirNews::Listens);
    let at = (Ipv4Addr::LOCALHOST, port).into();
    let mut phone = Phone::connect(at, &scanned.mac).unwrap();
    is_in(&phone.login(&signer, &scanned.seal));
}

#[test]
fn the_mac_does_not_slow_it_down_as_long_as_it_listens() {
    let (mut mac, _, _, phone) = paired(limits());
    assert!(mac.ground.is_quick());
    mac.talk.order(AirOrder::Off);
    mac.ends();
    drop(phone);
    assert!(!mac.ground.is_quick(), "off");
    let ground = Arc::clone(&mac.ground);
    let mac = Mac::start(&ground, limits(), AirOrder::AsKept);
    mac.ends();
    assert!(!ground.is_quick(), "it stays off");
    let mut mac = Mac::start(&ground, limits(), AirOrder::On);
    mac.hears_of(&AirNews::Listens);
    assert!(ground.is_quick(), "on again");
    mac.talk.order(AirOrder::RemoveAll);
    mac.ends();
    assert!(!ground.is_quick(), "nobody is paired");
}

fn free_port() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.local_addr().unwrap().port()
}

#[test]
fn a_phone_that_expects_another_mac_ends_the_handshake() {
    let mut mac = Mac::start(&Made::new(), limits(), AirOrder::Code);
    let scanned = mac.code();
    assert!(Phone::connect(scanned.at, &Identity::make().unwrap()).is_err());
    assert!(Phone::connect(scanned.at, &scanned.mac).is_ok());
}

#[test]
fn who_speaks_no_tls_gets_nothing_of_draken() {
    let mut mac = Mac::start(&Made::new(), limits(), AirOrder::Code);
    let scanned = mac.code();
    let mut line = TcpStream::connect(scanned.at).unwrap();
    line.set_read_timeout(Some(PATIENCE)).unwrap();
    line.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
    let mut answer = Vec::new();
    // The end of the connection may come as an error or as an end.
    line.read_to_end(&mut answer).unwrap_or_default();
    // At most the alert of TLS, which is seven bytes.
    assert!(answer.len() <= 7, "{answer:?}");
}

#[test]
fn a_stranger_is_refused_whatever_they_say() {
    let mut mac = Mac::start(&Made::new(), limits(), AirOrder::Code);
    let scanned = mac.code();
    for said in [
        json!("alive"),
        json!({"back": {"ticket": "x"}}),
        json!({"login": {"sign": "x"}}),
        json!({"login": {"sign": "x", "code": scanned.code}}),
        json!({"pair": {"code": "x", "key": "x", "name": "x", "sign": "x"}}),
        json!({"type": {"id": 1, "text": "ls"}}),
        json!([1, 2]),
    ] {
        let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
        phone.say(&said);
        if let Ok(answer) = phone.hear() {
            assert_eq!(answer, json!("no"), "{said}");
            assert!(phone.is_ended());
        }
        rests(millis(5));
    }
    assert_eq!(mac.ground.kept().unwrap(), Kept::default());
}

#[test]
fn a_message_over_the_limit_ends_the_connection_before_it_is_there() {
    let (mut mac, _signer, scanned, mut phone) = paired(limits());
    let mut stranger = Phone::connect(scanned.at, &scanned.mac).unwrap();
    stranger.line.write_all(&4_097_u32.to_be_bytes()).unwrap();
    assert!(stranger.is_ended());
    phone.line.write_all(&65_537_u32.to_be_bytes()).unwrap();
    while !phone.is_ended() {}
    mac.hears_of(&AirNews::Out(1));
}

#[test]
fn an_address_that_was_refused_waits() {
    let limits = AirLimits {
        refuse_max: PATIENCE,
        ..limits()
    };
    let mut mac = Mac::start(&Made::new(), limits, AirOrder::Code);
    let scanned = mac.code();
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    phone.say(&json!("alive"));
    assert_eq!(phone.hear().unwrap(), json!("no"));
    assert!(Phone::connect(scanned.at, &scanned.mac).is_err());
    rests(millis(1_100));
    assert!(Phone::connect(scanned.at, &scanned.mac).is_ok());
}

#[test]
fn no_more_strangers_are_heard_than_there_are_doors() {
    let limits = AirLimits {
        doors: 2,
        ..limits()
    };
    let mut mac = Mac::start(&Made::new(), limits, AirOrder::Code);
    let scanned = mac.code();
    let first = Phone::connect(scanned.at, &scanned.mac).unwrap();
    let _second = Phone::connect(scanned.at, &scanned.mac).unwrap();
    assert!(Phone::connect(scanned.at, &scanned.mac).is_err());
    drop(first);
    let until = Instant::now() + PATIENCE;
    while Phone::connect(scanned.at, &scanned.mac).is_err() {
        assert!(Instant::now() < until, "the place is never free");
    }
}

#[test]
fn who_is_silent_is_not_waited_for() {
    let quick = AirLimits {
        finger: millis(80),
        send: millis(80),
        quiet: millis(200),
        ..limits()
    };
    let mut mac = Mac::start(&Made::new(), quick, AirOrder::Code);
    let scanned = mac.code();
    // In the handshake, and after it.
    let mut line = TcpStream::connect(scanned.at).unwrap();
    line.set_read_timeout(Some(PATIENCE)).unwrap();
    assert_eq!(line.read(&mut [0; 8]).unwrap_or(0), 0);
    let mut stranger = Phone::connect(scanned.at, &scanned.mac).unwrap();
    assert!(stranger.is_ended());
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    is_in(&phone.pair(&Signer::new(), &scanned));
    mac.hears_of(&AirNews::In(1));
    mac.hears_of(&AirNews::Out(1));
}

#[test]
fn a_code_that_nobody_uses_ends_all_of_it() {
    let quick = AirLimits {
        code: millis(60),
        ..limits()
    };
    let mut mac = Mac::start(&Made::new(), quick, AirOrder::Code);
    let scanned = mac.code();
    mac.hears_of(&AirNews::CodeOver);
    mac.ends();
    assert!(TcpStream::connect_timeout(&scanned.at, millis(500)).is_err());
    let mut mac = Mac::start(&Made::new(), limits(), AirOrder::Code);
    let scanned = mac.code();
    mac.talk.order(AirOrder::NoCode);
    mac.ends();
    assert!(TcpStream::connect_timeout(&scanned.at, millis(500)).is_err());
    assert!(!mac.ground.is_quick());
}

#[test]
fn removing_ends_the_connection_and_the_old_key_is_refused() {
    let (mut mac, signer, scanned, mut phone) = paired(limits());
    mac.talk.order(AirOrder::Remove(1));
    while !phone.is_ended() {}
    mac.hears_of(&kept(&[], false));
    mac.ends();
    assert_eq!(mac.ground.kept().unwrap(), Kept::default());
    assert_eq!(mac.ground.identity().unwrap(), None);
    let ground = Arc::clone(&mac.ground);
    let mut mac = Mac::start(&ground, limits(), AirOrder::Code);
    let now = mac.code();
    assert_ne!(now.seal, scanned.seal, "it is another Mac now");
    assert!(Phone::connect(now.at, &scanned.mac).is_err());
    let mut phone = Phone::connect(now.at, &now.mac).unwrap();
    assert_eq!(phone.login(&signer, &now.seal), json!("no"));
    rests(millis(5));
    let mut phone = Phone::connect(now.at, &now.mac).unwrap();
    let code = &scanned.code;
    let sign = signer.sign(Purpose::Login, &phone.random, &now.seal);
    phone.say(&json!({"login": {"sign": sign, "code": code}}));
    assert_eq!(phone.hear().unwrap(), json!("no"), "the old code neither");
}

#[test]
fn a_phone_that_cannot_be_written_down_is_not_paired() {
    let mut mac = Mac::start(&Made::new(), limits(), AirOrder::Code);
    let scanned = mac.code();
    mac.ground.cannot_write.store(true, Ordering::SeqCst);
    let mut phone = Phone::connect(scanned.at, &scanned.mac).unwrap();
    assert_eq!(phone.pair(&Signer::new(), &scanned), json!("no"));
    mac.hears(|news| matches!(news, AirNews::Trouble(_)).then_some(()));
    assert_eq!(mac.ground.kept().unwrap(), Kept::default());
}

#[test]
fn without_wifi_it_says_so_and_tries_again() {
    let ground = Made::new();
    ground.has_wifi.store(false, Ordering::SeqCst);
    let quick = AirLimits {
        look: millis(1),
        look_max: millis(1),
        ..limits()
    };
    let mut mac = Mac::start(&ground, quick, AirOrder::Code);
    mac.hears(|news| matches!(news, AirNews::Fails(_)).then_some(()));
    ground.has_wifi.store(true, Ordering::SeqCst);
    // The least wait is a second.
    mac.hears_of(&AirNews::Listens);
    mac.code();
}

#[test]
fn a_port_that_is_taken_is_told() {
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let mut mac = Mac::start(&Made::new(), AirLimits { port, ..limits() }, AirOrder::Code);
    let why = mac.hears(|news| match news {
        AirNews::Fails(why) => Some(why),
        AirNews::Kept { .. }
        | AirNews::Paired { .. }
        | AirNews::Code(_)
        | AirNews::CodeOver
        | AirNews::Listens
        | AirNews::Trouble(_)
        | AirNews::Full(_)
        | AirNews::In(_)
        | AirNews::Out(_)
        | AirNews::Does(..) => None,
    });
    assert!(
        why.starts_with(&format!("listening at port {port}")),
        "{why}"
    );
}

#[test]
fn a_stop_ends_every_thread_whatever_it_does() {
    let (mut mac, _signer, scanned, _phone) = paired(limits());
    // One in the handshake, and one that has not proved anything.
    let _line = TcpStream::connect(scanned.at).unwrap();
    let _stranger = Phone::connect(scanned.at, &scanned.mac).unwrap();
    // It waits for its threads, and no longer than a write may take: sooner than that all of them have ended.
    let began = Instant::now();
    mac.talk.stop();
    mac.ends();
    assert!(began.elapsed() < PATIENCE / 2);
}

#[test]
fn the_letters_of_a_code_are_not_printed() {
    let news = AirNews::Code(told::Told("letters".to_owned()));
    assert_eq!(format!("{news:?}"), "Code(hidden)");
}

#[test]
fn a_phone_that_reads_nothing_holds_up_nobody() {
    let quick = AirLimits {
        send: millis(300),
        ..limits()
    };
    let (mut mac, _signer, _scanned, _phone) = paired(quick);
    let much = "x".repeat(1_000_000);
    let mut longest = Duration::ZERO;
    for count in 0..60 {
        let began = Instant::now();
        mac.talk.show(drum(&format!("{count}{much}")));
        longest = longest.max(began.elapsed());
        rests(millis(5));
    }
    assert!(longest < millis(100), "{longest:?}");
    mac.hears_of(&AirNews::Out(1));
}
