//! YOUlauncher: who plays with YOUlauncher in a LAN world, for the logo beside their names. The
//! host knows each client's brand (Horizon's is "horizon") and sends the list to those clients
//! every few seconds on [`CHANNEL`]; a client keeps the last list it got ([`is_marked`]). Without
//! it, only players signed in to Horizon's cosmetics service had the logo, never offline ones.

use std::sync::Mutex;

/// The play-phase custom payload: the marked players' UUIDs, 16 bytes each (big-endian).
pub const CHANNEL: &str = "youlauncher:marks";

/// The last list the host sent.
static MARKED: Mutex<Vec<u128>> = Mutex::new(Vec::new());

/// The payload for `players`.
pub fn encode(players: impl Iterator<Item = u128>) -> Vec<u8> {
    players.flat_map(u128::to_be_bytes).collect()
}

/// The most players a list may name: a LAN world has a few. A bigger payload (from any server,
/// which can send this channel too) is ignored, so it never slows the name tags down.
const MAX_PLAYERS: usize = 256;

/// A list from the host: it replaces the last one. It is only compared with players' UUIDs: no
/// text is read from it and nothing else is done with it.
pub fn receive(data: &[u8]) {
    if data.len() > MAX_PLAYERS * 16 {
        return;
    }
    let players = data
        .chunks_exact(16)
        .filter_map(|c| <[u8; 16]>::try_from(c).ok())
        .map(u128::from_be_bytes)
        .collect();
    *MARKED.lock().unwrap_or_else(|e| e.into_inner()) = players;
}

/// Whether the host said `uuid` plays with YOUlauncher.
pub fn is_marked(uuid: u128) -> bool {
    uuid != 0 && MARKED.lock().unwrap_or_else(|e| e.into_inner()).contains(&uuid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_comes_back_as_sent() {
        receive(&encode([7u128, 1 << 100].into_iter()));
        assert!(is_marked(7) && is_marked(1 << 100) && !is_marked(8));
        // Too long: ignored, the last list stays.
        receive(&vec![1u8; (MAX_PLAYERS + 1) * 16]);
        assert!(is_marked(7));
    }
}
