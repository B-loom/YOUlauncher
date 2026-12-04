//! YOUlauncher's Streamer page: a Twitch channel's chat in the game's chat, for the player only
//! (`chat_line`: a client line, never sent to a server), in single player and on servers alike.
//! Options > Horizon Settings > Streamer: the switch and the channel, kept in
//! `horizon-extras.txt`. A thread of its own reads the channel's public chat anonymously over
//! Twitch's IRC interface (`irc.chat.twitch.tv`, a `justinfan` nickname: read only, no account,
//! nothing is ever posted), reconnects when the connection drops or the channel changes, and
//! queues the messages for the game's tick ([`Game::tick_twitch`]).
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use super::Game;
use horizon_client::text::Text;
use horizon_hooks::pages::{Act, Label, Page, Place, Row};
use horizon_hooks::settings::Store;

const KEY_ON: &str = "youlauncherTwitchChat";
const KEY_CHANNEL: &str = "youlauncherTwitchChannel";
/// Messages kept while the game doesn't take them (a menu, a loading screen).
const QUEUE: usize = 50;
/// Twitch's purple, for the `[Twitch]` tag.
const TWITCH: u32 = 0x9146FF;

static ON: AtomicBool = AtomicBool::new(false);
static CHANNEL: Mutex<String> = Mutex::new(String::new());
/// Bumped at each change of the switch or the channel: the thread reconnects.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static STATUS: Mutex<String> = Mutex::new(String::new());
static MESSAGES: Mutex<VecDeque<Message>> = Mutex::new(VecDeque::new());
static THREAD: OnceLock<()> = OnceLock::new();

struct Message {
    name: String,
    color: Option<u32>,
    text: String,
}

fn channel() -> String {
    CHANNEL.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_status(text: String) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text;
}

/// A channel name as Twitch writes it: its login, lower case, without `#` or the address.
fn clean(name: &str) -> String {
    let name = name.trim().trim_start_matches('#');
    let name = name.rsplit('/').next().unwrap_or(name);
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(25)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn changed() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    start();
}

/// The settings' lines, for `horizon_hooks::settings::register`.
pub(in crate::game) static STORE: Lines = Lines;
pub(in crate::game) struct Lines;

impl Store for Lines {
    fn file(&self) -> &'static str {
        "horizon-extras.txt"
    }
    fn owns(&self, key: &str) -> bool {
        key == KEY_ON || key == KEY_CHANNEL
    }
    fn load(&self, key: &str, value: &str) {
        match key {
            KEY_ON => ON.store(value == "true", Ordering::Relaxed),
            _ => *CHANNEL.lock().unwrap_or_else(|e| e.into_inner()) = clean(value),
        }
        changed();
    }
    fn save(&self, line: &mut dyn FnMut(&str, &str)) {
        line(KEY_ON, if ON.load(Ordering::Relaxed) { "true" } else { "false" });
        line(KEY_CHANNEL, &channel());
    }
    fn is_default(&self) -> bool {
        !ON.load(Ordering::Relaxed) && channel().is_empty()
    }
}

/// Options > Horizon Settings > Streamer.
pub(in crate::game) static PAGE: Streamer = Streamer;
pub(in crate::game) struct Streamer;

impl Page for Streamer {
    fn id(&self) -> &'static str {
        "youlauncher.streamer"
    }
    fn title(&self) -> &'static str {
        "youlauncher.streamer"
    }
    fn place(&self) -> Place {
        Place::HorizonSettings
    }
    fn rows(&self, rows: &mut Vec<Row>) {
        rows.push(Row::Heading("youlauncher.streamer.twitch"));
        rows.push(Row::Toggle {
            label: "youlauncher.streamer.twitch_chat",
            on: ON.load(Ordering::Relaxed),
        });
        // The options shell has no text fields: the channel is set with `/twitch <channel>`.
        let name = channel();
        rows.push(Row::Note(if name.is_empty() {
            horizon_client::lang::get("youlauncher.streamer.no_channel")
        } else {
            horizon_client::lang::get("youlauncher.streamer.channel_is").replace("%s", &name)
        }));
        let status = STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !status.is_empty() {
            rows.push(Row::Note(status));
        }
    }
    fn act(&self, row: usize, act: Act) {
        match (row, act) {
            (1, Act::Press | Act::PressBack) => {
                ON.fetch_xor(true, Ordering::Relaxed);
                changed();
            }
            _ => {}
        }
    }
    fn tooltip(&self, row: usize) -> Option<Label> {
        match row {
            1 => Some(Label::Key("youlauncher.streamer.twitch_chat.tooltip")),
            2 => Some(Label::Key("youlauncher.streamer.channel.tooltip")),
            _ => None,
        }
    }
}

/// The arguments of a typed `/twitch` (`/twitch`, `/twitch <channel>`, `/twitch off`).
pub(in crate::game) fn chat_command(message: &str) -> Option<&str> {
    let rest = message.strip_prefix("/twitch")?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim())
}

/// Registers the page and its lines, before the hooks are sealed.
pub(in crate::game) fn register() -> Result<(), horizon_hooks::TooLate> {
    horizon_hooks::settings::register(&STORE)?;
    horizon_hooks::pages::register(&PAGE)?;
    Ok(())
}

fn start() {
    THREAD.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("youlauncher-twitch".into())
            .spawn(run);
    });
}

/// The reader: waits while the switch is off, else stays connected to the channel.
fn run() {
    loop {
        let generation = GENERATION.load(Ordering::Relaxed);
        let name = channel();
        if !ON.load(Ordering::Relaxed) || name.is_empty() {
            set_status(String::new());
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        set_status(horizon_client::lang::get("youlauncher.streamer.connecting").replace("%s", &name));
        if let Err(e) = read_channel(&name, generation) {
            set_status(horizon_client::lang::get("youlauncher.streamer.error").replace("%s", &e.to_string()));
            // Twitch asks clients not to reconnect in a loop.
            for _ in 0..20 {
                if GENERATION.load(Ordering::Relaxed) != generation {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

fn read_channel(name: &str, generation: u64) -> std::io::Result<()> {
    let mut stream = TcpStream::connect(("irc.chat.twitch.tv", 6667))?;
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    let nick = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(12345, |d| d.subsec_nanos() % 90_000 + 10_000);
    write!(
        stream,
        "CAP REQ :twitch.tv/tags\r\nNICK justinfan{nick}\r\nJOIN #{name}\r\n"
    )?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    loop {
        if GENERATION.load(Ordering::Relaxed) != generation {
            return Ok(());
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => return Err(std::io::Error::other("Twitch closed the connection")),
            Ok(_) => {}
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
            Err(e) => return Err(e),
        }
        let text = line.trim_end();
        if let Some(server) = text.strip_prefix("PING ") {
            write!(stream, "PONG {server}\r\n")?;
        } else if text.contains(" JOIN #") || text.contains(" 366 ") {
            set_status(horizon_client::lang::get("youlauncher.streamer.connected").replace("%s", name));
        } else if let Some(message) = parse(text) {
            let mut queue = MESSAGES.lock().unwrap_or_else(|e| e.into_inner());
            if queue.len() >= QUEUE {
                queue.pop_front();
            }
            queue.push_back(message);
        }
    }
}

/// `@tags :login!login@login.tmi.twitch.tv PRIVMSG #channel :text`: who and what.
fn parse(line: &str) -> Option<Message> {
    let (tags, rest) = match line.strip_prefix('@') {
        Some(tagged) => tagged.split_once(' ')?,
        None => ("", line),
    };
    let (prefix, rest) = rest.strip_prefix(':')?.split_once(' ')?;
    let rest = rest.strip_prefix("PRIVMSG ")?;
    let (_, text) = rest.split_once(" :")?;
    let login = prefix.split('!').next().unwrap_or(prefix);
    let tag = |key: &str| {
        tags.split(';')
            .find_map(|t| t.strip_prefix(key).and_then(|v| v.strip_prefix('=')))
            .filter(|v| !v.is_empty())
    };
    let name = tag("display-name").unwrap_or(login).replace("\\s", " ");
    let color = tag("color").and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok());
    // A /me message: ACTION in \x01.
    let text = text.strip_prefix("\u{1}ACTION ").map_or(text, |t| t.trim_end_matches('\u{1}'));
    Some(Message {
        name,
        color,
        text: text.to_owned(),
    })
}

impl Game<'_> {
    /// `/twitch <channel>` turns the Twitch chat on for that channel, `/twitch off` turns it off,
    /// `/twitch` says where it stands. Saved at once, as the options screen saves.
    pub(in crate::game) fn twitch_command(&mut self, args: &str) {
        let reply = if args.eq_ignore_ascii_case("off") {
            ON.store(false, Ordering::Relaxed);
            horizon_client::lang::get("youlauncher.streamer.off")
        } else if !args.is_empty() && !clean(args).is_empty() {
            let name = clean(args);
            *CHANNEL.lock().unwrap_or_else(|e| e.into_inner()) = name.clone();
            ON.store(true, Ordering::Relaxed);
            horizon_client::lang::get("youlauncher.streamer.on").replace("%s", &name)
        } else {
            let status = STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if status.is_empty() { horizon_client::lang::get("youlauncher.streamer.usage") } else { status }
        };
        changed();
        self.settings.save(&Self::options_path());
        self.chat_line(Text::colored("[Twitch] ", TWITCH).append(Text::literal(reply)));
    }

    /// The chat lines Twitch sent since the last tick, in the world's chat (only this player's).
    pub(in crate::game) fn tick_twitch(&mut self) {
        if self.title.is_some() || !ON.load(Ordering::Relaxed) {
            return;
        }
        let messages: Vec<Message> = MESSAGES.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
        for m in messages {
            let line = Text::colored("[Twitch] ", TWITCH)
                .append(Text::colored(m.name, m.color.unwrap_or(TWITCH)))
                .append(Text::literal(": "))
                .append(Text::literal(m.text));
            self.chat_line(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tagged_privmsg_gives_its_name_colour_and_text() {
        let m = parse("@badge-info=;color=#1E90FF;display-name=Le\\sStreamer;emotes= :lestreamer!lestreamer@lestreamer.tmi.twitch.tv PRIVMSG #chaine :salut tout le monde").unwrap();
        assert_eq!(m.name, "Le Streamer");
        assert_eq!(m.color, Some(0x1E90FF));
        assert_eq!(m.text, "salut tout le monde");
        assert!(parse(":tmi.twitch.tv 001 justinfan1 :Welcome").is_none());
        assert_eq!(clean("https://www.twitch.tv/MaChaine"), "machaine");
    }
}
