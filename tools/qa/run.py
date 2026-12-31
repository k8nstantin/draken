#!/usr/bin/env python3
"""Tries Draken in real windows, as specs/qa.xml says.

  tools/qa/run.py                 everything but full screen
  tools/qa/run.py --full-screen   that too; it takes the whole screen for some seconds
  tools/qa/run.py --cluster       only the part with the clusters, the drum, the map and the calls; it is no whole QA
  tools/qa/run.py --cluster glass  of that part only the clicks through the glass
  tools/qa/run.py --features      only the part with every feature that is set by key, menu or panel; it is no whole QA
  tools/qa/run.py --called        only the parts with the one list and the drum of Draken; it is no whole QA
  tools/qa/run.py --drum-menu     only the part of issue 34: the one menu, the outlines, Make virtual, the size of the drum
  tools/qa/run.py --phones        only Control remotely: codes, two phones at once, their list, off and on
  tools/qa/run.py --looks         only draws the pictures and judges them, and opens no window; a whole run does it too
  tools/qa/run.py --judged        only what the operator rejected on 2026-12-28, in real windows
  tools/qa/run.py --build         only builds the copy, and opens no window

It works on a copy in target/qa and starts it with a home folder of its own. It exits with 0 when every check passed,
with 1 when one failed, and with 2 when it could not be run.
"""

import argparse
import getpass
import importlib.util
import json
import os
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PLACE = ROOT / "target" / "qa"
COPY, WINIT, ARBOARD, BUILD, REPORT, FAILED = (
    PLACE / name for name in ("copy", "winit", "arboard", "build", "last.log", "failed"))
SCRIPTS = ("script.rs", "clusters.rs", "features.rs", "called.rs", "one_list.rs", "drum_menu_look.rs",
           "judged.rs", "phones.rs")

# The pictures that are judged and looked at, the program that draws them, and its parts, which run side by side.
LOOKS = PLACE / "looks"
LOOKS_BUILD = ROOT / "target" / "qa_looks"
LOOKS_PARTS = ("through", "sides", "low", "small", "palettes", "virtuals", "drum")
LOOKS_LONGEST_SECS = 300

LONGEST_SECS = 2400
LOOK_SECS = 0.5
LEAVE_SECS = 5
FLOOD_LINES = 400_000
# Smaller letters, so that 12 splits have room in one window. A phone is listened for on this computer alone.
SETTINGS = 'font_size = 12.0\nphone_address = "127.0.0.1"\n'
# What a terminal prints when it is opened. The script writes the same.
OWN_TAG = re.compile(r"^q42(w\d+t\d+)e$")
SESSION = re.compile(r"^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")

# The number that the mouse events of the script bear, here and in script.rs. Only an event of the mouse is asked for
# its number: a wheel or a gesture of the operator has none, the Mac throws when it is asked, and the copy ended with an
# abort when the operator turned the wheel over one of its windows.
BEARS = ("{ use objc2_app_kit::NSEventType as Kind;\n"
         "        let of_the_mouse = matches!(unsafe { event.r#type() }, Kind::LeftMouseDown | Kind::LeftMouseUp\n"
         "            | Kind::RightMouseDown | Kind::RightMouseUp | Kind::OtherMouseDown | Kind::OtherMouseUp\n"
         "            | Kind::MouseMoved | Kind::LeftMouseDragged | Kind::RightMouseDragged | Kind::OtherMouseDragged);\n"
         "        if !of_the_mouse || unsafe { event.eventNumber() } != 777 { return; } }")

# The clipboard of the copy, here and in features.rs: the operator's is neither read nor written.
CLIPBOARD = "draken_qa"

# What is changed in the copies: the file, the words that stand there once, and the words that take their place.
CHANGES = [
    (COPY / "Cargo.toml", '"NSEvent", "NSImage", "NSResponder"',
     '"NSEvent", "NSGraphicsContext", "NSImage", "NSResponder", "NSRunningApplication"'),
    (COPY / "Cargo.toml", '"NSData", "NSGeometry", "NSProcessInfo", "NSString", "NSTimeZone"',
     '"NSData", "NSDate", "NSGeometry", "NSProcessInfo", "NSString", "NSTimeZone"'),
    (COPY / "Cargo.toml", 'unsafe_code = "deny"', 'unsafe_code = "allow"'),
    # The script reaches the windows through the events of the app.
    (COPY / "src/app.rs", "/// What other threads tell the window's thread.\n",
     "#[path = \"script.rs\"]\npub mod script;\n\n/// What other threads tell the window's thread.\n"),
    (COPY / "src/app.rs", "    Fonts(Box<dyn Fonts + Send>),\n",
     "    Fonts(Box<dyn Fonts + Send>),\n    /// The script asks something.\n    Script(script::Work),\n"),
    (COPY / "src/app.rs", "\nstruct App {", "\npub struct App {"),
    (COPY / "src/app.rs", "    let ways = Ways {\n",
     "    script::start(events.create_proxy());\n    let ways = Ways {\n"),
    (COPY / "src/app.rs", "fn user_event(&mut self, _: &ActiveEventLoop, news: News) {\n        match news {\n",
     "fn user_event(&mut self, events: &ActiveEventLoop, news: News) {\n        match news {\n"
     "            News::Script(work) => work(self, events),\n"),
    (COPY / "src/happened.rs",
     "        WindowEvent::MouseInput { state, button, .. } => mouse(desk, shown.mods, button, state),\n",
     "        WindowEvent::MouseInput { state, button, .. } => {\n            crate::app::script::heard();\n"
     "            mouse(desk, shown.mods, button, state);\n        }\n"),
    # It opens on top, without the keyboard.
    (COPY / "src/app.rs", "        .with_default_menu(false)\n",
     "        .with_default_menu(false)\n"
     "        .with_activation_policy(winit::platform::macos::ActivationPolicy::Accessory)\n"
     "        .with_activate_ignoring_other_apps(false)\n"),
    (COPY / "src/app.rs", "            .with_transparent(true)\n",
     "            .with_active(false)\n            .with_transparent(true)\n"),
    (COPY / "src/shown.rs", "window.set_minimized(false);\n                window.focus_window();\n",
     "crate::app::script::raise(window);\n"),
    # So does a click on the drum or the map, which gives the keyboard back to the window.
    (COPY / "src/app.rs", "            shown.window.focus_window();\n",
     "            script::raise(&shown.window);\n"),
    (COPY / "src/happened.rs", "                shown.window.focus_window();\n",
     "                crate::app::script::raise(&shown.window);\n"),
    (COPY / "src/app.rs", "        self.shown.insert(number, shown);",
     "        script::raise(&shown.window);\n        self.shown.insert(number, shown);\n"
     "        script::in_front(self, number);"),
    # The keyboard is not at the copy: which window has the keys goes by what the script and Draken bring to the front.
    (COPY / "src/app.rs", "            shown.covered = covered;\n",
     "            shown.covered = covered;\n"
     "            shown.focused = script::has_keys(*number, shown.focused, covered, self.windows.order()[0]);\n"),
    (COPY / "src/app.rs", "        // A window that closed may have had the mouse on its edge.\n",
     "        if order == Order::Front {\n            script::in_front(self, number);\n        }\n"
     "        // A window that closed may have had the mouse on its edge.\n"),
    # The mouse is where the script says.
    (COPY / "src/hand.rs", "fn mouse_on_screen() -> [f64; 2] {\n",
     "fn mouse_on_screen() -> [f64; 2] {\n    if let Some(at) = crate::app::script::mouse() {\n        return at;\n"
     "    }\n"),
    # What the script looks at.
    (COPY / "src/desk/rooms.rs", "    pub(super) fn room(", "    pub fn room("),
    (COPY / "src/desk/rooms.rs", "    pub(super) fn root_of(", "    pub fn root_of("),
    (COPY / "src/desk/shells.rs", "    pub(super) fn numbers(", "    pub fn numbers("),
    (COPY / "src/desk/standing.rs", "    pub(super) fn place_at(", "    pub fn place_at("),
    (COPY / "src/desk/standing.rs", "    pub(super) fn is_in_view(", "    pub fn is_in_view("),
    (COPY / "src/desk/turning.rs", "    pub(super) fn stage(", "    pub fn stage("),
    (COPY / "src/desk/calling.rs", "    pub(super) fn caller(", "    pub fn caller("),
    (COPY / "src/desk/called.rs", "    pub(super) fn arrows(", "    pub fn arrows("),
    (COPY / "src/desk/standing.rs", "    pub(super) fn place_of(", "    pub fn place_of("),
    # The frames that the window over the screen is given to paint.
    (COPY / "src/shown.rs", "        desk.take_over(Box::new(canvas_of(&window)));\n",
     "        desk.take_over(Box::new(crate::app::script::Watched(canvas_of(&window))));\n"),
    (COPY / "src/desk/edging.rs", "    fn near(&self)", "    pub(super) fn near(&self)"),
    (COPY / "src/desk/through.rs", "    pub(super) fn bulge(", "    pub fn bulge("),
    (COPY / "src/desk/over.rs", "    /// The part of the screen that windows may take, in points; the window itself",
     "    /// Where a place is on the map, in pixels of its window; none while there is no map.\n"
     "    pub fn spot_on_map(&self, wanted: crate::cluster::At) -> Option<[f32; 2]> {\n"
     "        let (map, [wide, high]) = (self.over.map.as_ref()?, self.over.size?);\n"
     "        let steps = |side: f32| (0..(side / 2.0) as usize).map(|step| step as f32 * 2.0);\n"
     "        let mut all = steps(high).flat_map(|y| steps(wide).map(move |x| [x, y]));\n"
     "        let [x, y] = all.find(|at| map.at(*at, self.layout_over([wide, high])) == Some(wanted))?;\n"
     "        Some([x + 4.0, y + 4.0])\n    }\n\n"
     "    /// The part of the screen that windows may take, in points; the window itself"),
    (COPY / "src/windows.rs", "    fn behind(\n", "    pub fn behind(\n"),
    (COPY / "src/desk.rs", "    /// Since Draken started.\n",
     "    /// The text that is marked in the selected terminal.\n    pub fn marked(&mut self) -> Option<String> {\n"
     "        self.front_mut()?.shell()?.selected()\n    }\n\n"
     "    /// Whether a press here means a cell of a terminal, and nothing that lies over it.\n"
     "    pub fn is_plain(&mut self, at: [f32; 2]) -> bool {\n"
     "        let was = std::mem::replace(&mut self.pointer.at, at);\n"
     "        let plain = self.near().is_none() && matches!(self.target(), pointer::Target::Cell(..));\n"
     "        self.pointer.at = was;\n        plain\n    }\n\n"
     "    /// The cluster of a main terminal.\n"
     "    pub fn cluster_of(&self, root: Number) -> Option<&crate::cluster::Cluster> {\n"
     "        self.clusters.get(&root).map(|kept| &kept.cluster)\n    }\n\n"
     "    /// Since Draken started.\n"),
    # The script reads the code as the camera of a phone does.
    (COPY / "src/wireless.rs", "            AirNews::Code(Told(letters)) => {\n",
     "            AirNews::Code(Told(letters)) => {\n                crate::app::script::code_is_shown(&letters);\n"),
    # Only the mouse of the script is heard, and its button counts as held outside of the window too.
    (WINIT / "src/platform_impl/macos/view.rs", "    fn mouse_motion(&self, event: &NSEvent) {\n",
     f"    fn mouse_motion(&self, event: &NSEvent) {{\n        {BEARS}\n"),
    (WINIT / "src/platform_impl/macos/view.rs",
     "    fn mouse_click(&self, event: &NSEvent, button_state: ElementState) {\n",
     f"    fn mouse_click(&self, event: &NSEvent, button_state: ElementState) {{\n        {BEARS}\n"),
    (WINIT / "src/platform_impl/macos/view.rs",
     "let mouse_buttons_down = unsafe { NSEvent::pressedMouseButtons() };", "let mouse_buttons_down = 1;"),
    # The wheel of the script does not come through the Mac. One that does is the operator's own, and the copy does not
    # hear it: under another name the Mac never calls this.
    (WINIT / "src/platform_impl/macos/view.rs", "        #[method(scrollWheel:)]\n",
     "        #[method(scrollWheelOfTheOperator:)]\n"),
    (ARBOARD / "src/platform/osx.rs", "msg_send![NSPasteboard::class(), generalPasteboard]",
     f'msg_send![NSPasteboard::class(), pasteboardWithName: ns_string!("{CLIPBOARD}")]'),
    # An event made by a script has no button number, but its kind says it.
    (WINIT / "src/platform_impl/macos/view.rs", "    match unsafe { event.buttonNumber() } {\n",
     "    use objc2_app_kit::NSEventType as Kind;\n"
     "    if matches!(unsafe { event.r#type() }, Kind::RightMouseDown | Kind::RightMouseUp) {\n"
     "        return MouseButton::Right;\n    }\n    match unsafe { event.buttonNumber() } {\n"),
]


class CannotRun(Exception):
    """Why the QA cannot be run."""


def said(*command):
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    if done.returncode:
        raise CannotRun(f"{' '.join(command[:3])} failed:\n{done.stderr.strip()}")
    return done.stdout


def sources():
    """Every file of the copies as it has to read, before the changes."""
    files = {}
    for name in said("git", "ls-files", "-co", "--exclude-standard", "--", "src", "config.example.toml", "Cargo.toml",
                     "Cargo.lock", "tests", "macos").splitlines():
        if (ROOT / name).is_file():
            files[COPY / name] = (ROOT / name).read_bytes()
    for name in SCRIPTS:
        if COPY / "src" / name in files:
            raise CannotRun(f"tools/qa/{name} has the name of a file of Draken, and would take its place in the copy")
        files[COPY / "src" / name] = Path(__file__).with_name(name).read_bytes()
    packages = json.loads(said("cargo", "metadata", "--locked", "--offline", "--format-version", "1"))["packages"]
    for copy in (WINIT, ARBOARD):
        [library] = [Path(one["manifest_path"]).parent for one in packages if one["name"] == copy.name]
        for path in library.rglob("*"):
            if path.is_file():
                files[copy / path.relative_to(library)] = path.read_bytes()
    return files


def changed(files):
    """The files with the changes in them. Words that are not there exactly once stop the run."""
    for path, old, new in CHANGES:
        text = files.get(path, b"").decode("utf-8")
        if text.count(old) != 1:
            raise CannotRun(f"{path.relative_to(PLACE)} has these words {text.count(old)} times and not once. "
                            f"Draken changed there: correct CHANGES in tools/qa/run.py.\n{old}")
        files[path] = text.replace(old, new).encode("utf-8")
    # Each copy stands alone and is no part of the workspace around it.
    patches = "".join(f'{copy.name} = {{ path = "{copy}" }}\n' for copy in (WINIT, ARBOARD))
    files[COPY / "Cargo.toml"] += f"\n[patch.crates-io]\n{patches}\n[workspace]\n".encode()
    for copy in (WINIT, ARBOARD):
        files[copy / "Cargo.toml"] += b"\n[workspace]\n"
    return files


def lay_out(files):
    """Writes only what differs, so that the next build is short."""
    for place in (COPY, WINIT, ARBOARD):
        for path in [p for p in place.rglob("*") if p.is_file() and p not in files]:
            path.unlink()
    for path, content in files.items():
        if path.name == "Cargo.lock" and path.is_file():
            continue  # cargo has added the two libraries of the script to it
        if not path.is_file() or path.read_bytes() != content:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)


def build():
    lock = COPY / "Cargo.lock"
    if lock.is_file() and lock.stat().st_mtime < (ROOT / "Cargo.lock").stat().st_mtime:
        lock.unlink()
    lay_out(changed(sources()))
    done = subprocess.run(["cargo", "build", "--release", "--offline", "--bin", "draken", "--target-dir", str(BUILD),
                           "--message-format", "short"], cwd=COPY, capture_output=True, text=True)
    if done.returncode:
        raise CannotRun("the copy does not build:\n" + "\n".join(
            line for line in done.stderr.splitlines() if "error" in line))
    return BUILD / "release" / "draken"


class Report:
    """Prints each line, keeps it in last.log, and counts."""

    def __init__(self):
        self.file = REPORT.open("w", encoding="utf-8")
        self.passed, self.failed, self.ended, self.expects = 0, [], 0, {}

    def line(self, line):
        word, _, rest = line.partition(" ")
        if word == "expect":
            key, _, value = rest.partition(" ")
            self.expects[key] = value
            return
        self.passed += word == "ok"
        # A check of before that tries what Draken no longer does on purpose: left out, and counted apart.
        self.ended += word == "ended"
        if word == "FAIL":
            self.failed.append(rest.strip().split(" | ")[0])
        print(line, flush=True)
        self.file.write(line + "\n")

    def check(self, name, wrong):
        """Passes when nothing is wrong."""
        self.line(f"FAIL  {name} | {wrong}" if wrong else f"ok    {name}")

    def end(self):
        """The last lines: the counts and what failed. Answers what the run exits with."""
        ended = f", {self.ended} ended by a later issue" if self.ended else ""
        failed = "".join(f"\n  {name}" for name in self.failed)
        self.line(f"\n{self.passed} passed, {len(self.failed)} failed{ended}{failed}")
        return 1 if self.failed else 0


def processes():
    """The parent, the memory in KiB and the start of every process."""
    table = {}
    for line in said("ps", "-axo", "pid=,ppid=,rss=,lstart=").splitlines():
        pid, parent, memory, start = line.split(None, 3)
        table[int(pid)] = (int(parent), int(memory), start)
    return table


def below(table, top):
    """The processes that this one started, and those that they started."""
    found, new = set(), {top}
    while new:
        new = {pid for pid, (parent, _, _) in table.items() if parent in new} - found
        found |= new
    return found


def drive(program, home, wanted, report, shells, name="Draken"):
    """Runs the copy to its end, and notes in `shells` each program it starts, with its start."""
    user = getpass.getuser()
    given = {"HOME": home, "USER": user, "LOGNAME": user, "SHELL": "/bin/zsh", "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
             "TMPDIR": tempfile.gettempdir(), "LANG": "en_US.UTF-8"}
    given |= {"QA_FULL_SCREEN": "1"} if wanted.full_screen else {}
    given |= {"QA_ONLY": wanted.only} if wanted.only else {}
    began, most = time.monotonic(), 0
    with (PLACE / "errors.log").open("w") as errors:
        draken = subprocess.Popen([program], env=given, cwd=home, stdout=subprocess.PIPE, stderr=errors, text=True)
    reader = threading.Thread(target=lambda: [report.line(line.rstrip("\n")) for line in draken.stdout], daemon=True)
    reader.start()
    try:
        while draken.poll() is None and time.monotonic() - began < LONGEST_SECS:
            table = processes()
            shells.update({pid: table[pid][2] for pid in below(table, draken.pid)})
            most = max(most, table.get(draken.pid, (0, 0, ""))[1])
            time.sleep(LOOK_SECS)
        late = draken.poll() is None
    finally:
        if draken.poll() is None:
            draken.kill()
        draken.wait()
        reader.join(timeout=5)
    report.line(f"note  {time.monotonic() - began:.0f} s in the windows, at most {most // 1024} MiB of memory")
    report.check(f"{name} ends by itself, with 0",
                 f"ended after {LONGEST_SECS} s" if late else draken.returncode and f"it ended with {draken.returncode}")


def begin_in_a_terminal(program, report):
    """Runs the copy once more, in a home of its own, with the setting that begins in a terminal and not with the drum."""
    home, shells = Path(tempfile.mkdtemp(prefix="draken_qa_")), {}
    try:
        (home / ".config/draken").mkdir(parents=True)
        (home / ".config/draken/config.toml").write_text(SETTINGS + 'start = "terminal"\n')
        (home / ".zshrc").touch()
        wanted = argparse.Namespace(full_screen=False, only="terminal")
        drive(program, str(home), wanted, report, shells, name="Draken, begun in a terminal,")
        report.check(f"none of the {len(shells)} programs of that run is left over", left_over(shells))
        log = home / "Library/Logs/draken/draken.log"
        lines = log.read_text(encoding="utf-8").splitlines() if log.is_file() else ["no log"]
        report.check("the log of that run has no warning and no error",
                     [line for line in lines if re.search(r"\b(WARN|ERROR)\b|^no log$", line)])
    finally:
        left_over(shells)
        remove(home)


OLD_TEXT = "0193f0a2-7c3e-7b1a-9f00-0123456789ab.txt"
YOUNG_TEXT = "0193f0a2-7c3e-7b1a-9f00-0123456789ac_shop.txt"
FOREIGN_TEXT = "notes.txt"


def all_virtual_and_remembered(program, report):
    """Two runs more in one home of their own, for issue 34. In the first the drum is left larger and darker, all
    terminals are made virtual and then closed, and saved text that is older than the time of the history is deleted
    at the start. The second starts in the same home and must have the drum as it was left."""
    home, shells = Path(tempfile.mkdtemp(prefix="draken_qa_")), {}
    try:
        (home / ".config/draken").mkdir(parents=True)
        (home / ".config/draken/config.toml").write_text(
            SETTINGS + 'history_ttl = "1 hour"\nhistory_check_secs = 60\n')
        (home / ".zshrc").touch()
        day = home / "draken" / "2026-01-05"
        day.mkdir(parents=True)
        long_ago = time.time() - 3 * 3600
        for name, changed in ((OLD_TEXT, long_ago), (FOREIGN_TEXT, long_ago), (YOUNG_TEXT, time.time())):
            (day / name).write_text("a saved text\n")
            (day / name).chmod(0o600)
            os.utime(day / name, (changed, changed))
        wanted = argparse.Namespace(full_screen=False, only="all_virtual")
        drive(program, str(home), wanted, report, shells, name="Draken, with all made virtual and all closed,")
        left = sorted(path.name for path in day.iterdir())
        report.check("with a time of one hour, the saved text of three hours ago is deleted at the start, and a young "
                     "one and a file that is not Draken's stay",
                     left != sorted((FOREIGN_TEXT, YOUNG_TEXT)) and left)
        log = home / "Library/Logs/draken/draken.log"
        lines = log.read_text(encoding="utf-8").splitlines() if log.is_file() else ["no log"]
        looked = [line for line in lines if "saved text looked through" in line]
        report.check("the log says that the saved text was looked through, with one deleted",
                     not any(re.search(r"\bdeleted=1\b", line) for line in looked) and (looked or "no such line"))
        texts = [path.read_text(encoding="utf-8") for path in (home / "draken").rglob("*.txt")]
        tags = [tag for tag in report.expects.get("closed_all", "").split(",") if tag]
        missing = [tag for tag in tags if not any(f"q42{tag}" in text.split() for text in texts)]
        report.check(f"on yes, Close all saved the text of each of the {len(tags)} terminals", missing or not tags)
        look = home / ".config/draken/look.toml"
        kept = look.read_text(encoding="utf-8") if look.is_file() else "no look file"
        steps = report.expects.get("drum_steps", "?")
        dark = re.search(r"^drum_opacity = (\S+)$", kept, re.M)
        report.check(f"the look file has the size of the drum, {steps} steps, and its darkness, which is not the first one",
                     not (re.search(rf"^drum_steps = {re.escape(steps)}$", kept, re.M)
                          and dark and abs(float(dark[1]) - 0.69) > 0.05) and kept)
        report.check("the log of that run has no warning and no error",
                     [line for line in lines if re.search(r"\b(WARN|ERROR)\b|^no log$", line)])
        wanted = argparse.Namespace(full_screen=False, only="remembered")
        drive(program, str(home), wanted, report, shells, name="Draken, started again in the same home,")
        report.check(f"none of the {len(shells)} programs of these two runs is left over", left_over(shells))
    finally:
        left_over(shells)
        remove(home)


def draw_of_readme():
    spec = importlib.util.spec_from_file_location("draw", ROOT / "tools" / "pictures" / "draw.py")
    draw = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(draw)
    return draw


def looks_source():
    """The program of the pictures of the README with another main: its windows, its drum and its desktop are used."""
    text = (ROOT / "tools" / "pictures" / "main.rs").read_text(encoding="utf-8")
    begin, end = text.index("fn main() {"), text.index("const SHIFTED: Mods")
    long_line = 'assert!(column < columns, "too long for {columns} letters: {line}");'
    if text.count(long_line) != 1:
        raise CannotRun("tools/pictures/main.rs changed: looks.py does not find where a line that is too long stops")
    return (text[:begin] + (Path(__file__).with_name("looks.rs")).read_text(encoding="utf-8") + text[end:]).replace(
        long_line, "if column + wide > columns { break; }")


def build_looks():
    (LOOKS_BUILD / "src").mkdir(parents=True, exist_ok=True)
    (LOOKS_BUILD / "src" / "main.rs").write_text(looks_source(), encoding="utf-8")
    for text in (ROOT / "tools" / "pictures").glob("*.txt"):
        shutil.copy(text, LOOKS_BUILD / "src" / text.name)
    for name in ("Cargo.lock", "rust-toolchain.toml"):
        shutil.copy(ROOT / name, LOOKS_BUILD / name)
    manifest = draw_of_readme().manifest().replace('name = "pictures"', 'name = "looks"')
    (LOOKS_BUILD / "Cargo.toml").write_text(manifest, encoding="utf-8")
    # The build folder of the README's pictures: the libraries are built there already.
    built = ROOT / "target" / "pictures" / "build"
    done = subprocess.run(["cargo", "build", "--quiet", "--offline", "--target-dir", str(built)], cwd=LOOKS_BUILD,
                          capture_output=True, text=True)
    if done.returncode:
        raise CannotRun("the program of the pictures does not build:\n" + done.stderr[-4000:])
    return built / "debug" / "looks"


def draw_looks(program, part):
    try:
        done = subprocess.run([program, str(LOOKS), part], capture_output=True, text=True, timeout=LOOKS_LONGEST_SECS)
    except subprocess.TimeoutExpired:
        return [f"FAIL  pictures: the part {part} is drawn | it took more than {LOOKS_LONGEST_SECS} s"]
    lines = done.stdout.splitlines()
    if done.returncode:
        lines.append(f"FAIL  pictures: the part {part} is drawn | {' '.join(done.stderr.split())[:300]}")
    return lines


def judged_looks():
    """Draws Draken as it looks where the operator found it wrong, all parts side by side, and judges the pictures.
    Draken's own renderer draws them and no window opens. They are kept: a check sees only what it was told to look for,
    so they are looked at by eye after each run too. Answers the lines of the report."""
    program = build_looks()
    shutil.rmtree(LOOKS, ignore_errors=True)
    LOOKS.mkdir(parents=True)
    with ThreadPoolExecutor(len(LOOKS_PARTS)) as parts:
        lines = [line for part in parts.map(lambda part: draw_looks(program, part), LOOKS_PARTS) for line in part]
        list(parts.map(lambda path: subprocess.run(["sips", "-s", "format", "png", "-Z", "1400", str(path), "--out",
                                                    str(path.with_suffix(".png"))], capture_output=True),
                       LOOKS.glob("*.bmp")))
    for path in LOOKS.glob("*.bmp"):
        path.unlink()
    lines.append(f"note  {len(list(LOOKS.glob('*.png')))} pictures to look at are in {LOOKS.relative_to(ROOT)}")
    return lines


def left_over(shells):
    """The programs that still run some seconds after Draken. They are ended: they were started here."""
    end = time.monotonic() + LEAVE_SECS
    while True:
        table = processes()
        left = [pid for pid, start in shells.items() if pid in table and table[pid][2] == start]
        if not left or time.monotonic() > end:
            break
        time.sleep(LOOK_SECS)
    for pid in left:
        subprocess.run(["kill", "-9", str(pid)], capture_output=True)
    return left


def remove(home):
    """A shell that ends may still write its history, so it is tried again."""
    end = time.monotonic() + LEAVE_SECS
    while home.exists():
        shutil.rmtree(home, ignore_errors=time.monotonic() < end)
        time.sleep(0.1)


def read_files(home, report):
    """The saved texts and the log, after the end."""
    folder, wants = home / "draken", report.expects
    texts = sorted(path for path in folder.rglob("*") if path.is_file())
    by_session, mixed, flooded, open_to_others = {}, [], False, []
    for path in texts:
        lines = [line.rstrip() for line in path.read_text(encoding="utf-8").splitlines()]
        tags = {found[1] for found in map(OWN_TAG.match, lines) if found}
        session = SESSION.match(path.name)
        by_session.setdefault(session[0] if session else path.name, set()).update(tags)
        if len(tags) != 1 or not session:
            mixed.append((path.name, sorted(tags)))
        if stat.S_IMODE(path.stat().st_mode) != 0o600:
            open_to_others.append(path.name)
        if tags == {wants.get("flood")}:
            counted = [int(line) for line in lines if line.isdigit()]
            flooded |= counted == list(range(1, FLOOD_LINES + 1))
    count = int(wants.get("terminals", 0))
    own = [min(tags) for tags in by_session.values() if len(tags) == 1]
    report.check(f"the text of each of the {count} terminals is saved in a file of its own",
                 not (count and len(set(own)) == len(own) == count) and f"{len(own)} sessions, {len(set(own))} texts")
    report.check("no file holds the text of another terminal", mixed)
    report.check("no name of a file or folder has a space in it",
                 [p.name for p in folder.rglob("*") if re.search(r"\s", p.name)])
    report.check("a folder with a space in its name gives an underscore",
                 not any(path.stem.endswith("_two_words") for path in texts) and "no file ends in _two_words")
    report.check("a second save of the same terminal is a second file",
                 not any(path.stem.endswith("_two_words_2") for path in texts) and "there is none")
    report.check(f"the {FLOOD_LINES} lines are all in the saved text, in order", not flooded and "they are not")
    report.check("only the operator may read the saved files", open_to_others)
    report.check("no half written file is left", [path.name for path in texts if path.suffix != ".txt"])
    log = (home / "Library/Logs/draken/draken.log").read_text(encoding="utf-8").splitlines()
    saved = sum("text saved" in line for line in log)
    report.check("the log has one line for each saved text", saved != len(texts) and f"{saved} lines, {len(texts)} files")
    report.check("the log has no warning and no error", [line for line in log if re.search(r"\b(WARN|ERROR)\b", line)])
    report.check("the log holds nothing that was typed", [line for line in log if re.search(r"q42|q\$|echo|seq ", line)])
    secrets = [one for key in ("codes", "phones") for one in wants.get(key, "").split(",") if one]
    report.check("the log holds no code and no name of a phone",
                 [line for line in log if any(one in line for one in secrets)] or (not secrets and "none was told"))
    report.check("the log holds no path of a dropped file", [line for line in log if "/dropped/" in line])


def main():
    options = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    options.add_argument("--full-screen", action="store_true", help="try full screen too; it takes the whole screen")
    only = options.add_mutually_exclusive_group()
    only.add_argument("--cluster", nargs="?", const="cluster", choices=["cluster", "glass"], dest="only",
                      help="only the part with the clusters, or only its clicks through the glass")
    only.add_argument("--features", action="store_const", const="features", dest="only",
                      help="only the part with every feature that is set by key, menu or panel")
    only.add_argument("--called", action="store_const", const="called", dest="only",
                      help="only the parts with the one list of all terminals and the drum of Draken")
    only.add_argument("--drum-menu", action="store_const", const="drum_menu", dest="only",
                      help="only the part of issue 34: the menu, the outlines, Make virtual and the size of the drum")
    only.add_argument("--behind", action="store_const", const="behind", dest="only",
                      help="only the drop on a window that lies behind another")
    only.add_argument("--judged", action="store_const", const="judged", dest="only",
                      help="only what the operator rejected on 2026-12-28: a virtual split, the sheets, the side lists")
    only.add_argument("--phones", action="store_const", const="phones", dest="only",
                      help="only Control remotely, with two phones that the script plays")
    only.add_argument("--looks", action="store_true", help="only draw the pictures and judge them, and open no window")
    only.add_argument("--build", action="store_true", help="only build the copy, and open no window")
    options = options.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(2))
    PLACE.mkdir(parents=True, exist_ok=True)
    if options.looks:
        report = Report()
        try:
            for line in judged_looks():
                report.line(line)
        except (CannotRun, OSError) as cause:
            print(f"qa: {cause}", file=sys.stderr)
            return 2
        return report.end()
    home, shells = Path(tempfile.mkdtemp(prefix="draken_qa_")), {}
    try:
        print("The copy is built. The first time takes some minutes.", flush=True)
        program = build()
        if options.build:
            print(f"The copy is built with every part in it: {program.relative_to(ROOT)}. No window was opened.")
            return 0
        (home / ".config/draken").mkdir(parents=True)
        (home / ".config/draken/config.toml").write_text(SETTINGS)
        (home / ".zshrc").touch()
        (home / "two words").mkdir()
        print("The windows open now. They lie on top, but your keys and your mouse stay yours: do not click on them.",
              flush=True)
        report = Report()
        if not options.only:
            for line in judged_looks():
                report.line(line)
        drive(program, str(home), options, report, shells)
        report.check(f"none of the {len(shells)} programs it started is left over", left_over(shells))
        before = len(report.failed)
        if options.only:
            report.line("skip  the other parts and the saved files: only in a whole QA")
            # Where the script stopped early stands in the log, which is read only in a whole QA.
            log = home / "Library/Logs/draken/draken.log"
            for line in log.read_text(encoding="utf-8").splitlines() if log.is_file() else []:
                if re.search(r"\b(WARN|ERROR)\b", line):
                    report.line(f"note  the log: {line}")
        else:
            read_files(home, report)
        shutil.rmtree(FAILED, ignore_errors=True)
        if len(report.failed) > before:
            shutil.copytree(home / "draken", FAILED)
            # The log too: a warning in it says little without the lines before it.
            shutil.copy(home / "Library/Logs/draken/draken.log", FAILED / "draken.log")
            report.line(f"note  the saved files and the log are kept in {FAILED}")
        if options.only in (None, "called"):
            begin_in_a_terminal(program, report)
        if options.only in (None, "drum_menu"):
            all_virtual_and_remembered(program, report)
    except (CannotRun, OSError) as cause:
        print(f"qa: {cause}", file=sys.stderr)
        return 2
    finally:
        left_over(shells)
        remove(home)
    return report.end()


if __name__ == "__main__":
    sys.exit(main())
