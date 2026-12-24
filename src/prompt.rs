//! The prompt with room for the monster, and what is taken out again when it is copied.

use crate::screen::Screen;

/// The letter that says where the monster sits. constant: a letter of the last private plane, which no font has.
pub const MARK: char = '\u{10f0a0}';
/// The width of the monster at the prompt, in cells. constant: two rows of cells hold its 18 x 14 pixels in six.
pub const CELLS: usize = 6;
/// The height of the monster at the prompt, in rows. constant: see `CELLS`.
pub const ROWS: usize = 2;
/// The arrows after the monster, in cells: `>>>`.
pub const ARROWS: usize = 3;

/// Which arrows after a monster are left out of the letters, because something else is drawn there. A monster is
/// known by the column and row of its mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Apart {
    /// None: they are letters like any others.
    None,
    /// Those of this monster.
    Only((usize, usize)),
    /// Those of every monster but this one.
    AllBut(Option<(usize, usize)>),
}

impl Apart {
    /// Whether the arrows of a monster are left out.
    #[must_use]
    pub fn takes(self, mark: (usize, usize)) -> bool {
        match self {
            Self::None => false,
            Self::Only(one) => one == mark,
            Self::AllBut(one) => one != Some(mark),
        }
    }
}

/// The last monster on the screen, by the column and row of its mark: the one of the prompt in use.
#[must_use]
pub fn live_mark(screen: &Screen) -> Option<(usize, usize)> {
    let place = screen.cells.iter().rposition(|cell| cell.char == MARK)?;
    let columns = screen.columns.max(1);
    Some((place % columns, place / columns))
}

/// The zsh part. zsh reads it first, because Draken points ZDOTDIR at its folder; it hands over to the operator's own
/// files at once. The token stands in braces: `$DRAKEN_TOKEN:end` is read by zsh as a file-name modifier.
pub const ZSH_PART: &str = r#"# Written by Draken at every start; changes here are lost.
if [[ -n ${DRAKEN_USER_ZDOTDIR-} ]]; then ZDOTDIR=$DRAKEN_USER_ZDOTDIR; else unset ZDOTDIR; fi
unset DRAKEN_USER_ZDOTDIR
[[ -r ${ZDOTDIR:-$HOME}/.zshenv ]] && source ${ZDOTDIR:-$HOME}/.zshenv
if [[ -o interactive && -n ${DRAKEN_TOKEN-} ]]; then
  export DRAKEN_TTY=$TTY
  autoload -Uz add-zsh-hook
  _draken_before_prompt() {
    local code=$?
    if [[ ${DRAKEN_PROMPT-} == monster && $PROMPT == "%n@%m %1~ %# " ]]; then
      PROMPT=$'\n'"%1~ %{%6G"$'\U10F0A0'"     %}>>> "
    fi
    print -n "\e]2;draken:${DRAKEN_TOKEN}:end:${code}\a"
    [[ $PWD == *[[:cntrl:]]* ]] || print -rn -- $'\e]2;'"draken:${DRAKEN_TOKEN}:at:${PWD}/"$'\a'
  }
  _draken_before_command() { print -n "\e]2;draken:${DRAKEN_TOKEN}:run\a" }
  add-zsh-hook precmd _draken_before_prompt
  add-zsh-hook preexec _draken_before_command
fi
"#;

/// Text as it is copied: without the monster and the room it takes.
#[must_use]
pub fn without_monster(text: &str) -> String {
    let mut parts = text.split(MARK);
    let mut clean = parts.next().unwrap_or("").to_owned();
    for part in parts {
        let mut room = CELLS - 1;
        clean.extend(part.chars().skip_while(|char| {
            let skip = *char == ' ' && room > 0;
            room = room.saturating_sub(1);
            skip
        }));
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_copied_holds_no_monster() {
        let row = format!("~/code {MARK}     >>> cargo test\nok");
        assert_eq!(without_monster(&row), "~/code >>> cargo test\nok");
        assert_eq!(without_monster(&format!("{MARK}  a{MARK}       b")), "a  b");
        assert_eq!(without_monster("no monster"), "no monster");
        assert_eq!(without_monster(&MARK.to_string()), "");
    }
}
