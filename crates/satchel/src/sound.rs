//! Sound out, and the microphone. Samples are 16 bit numbers; with two channels
//! left and right take turns.
use crate::{call, Error, Result};
use serde_json::json;
use std::fs::File;
use std::io::{Read, Write};

/// Plays what is written to it. Writing waits while enough is waiting to be heard.
pub struct Player(File);

/// Opens the speakers. Nobody is asked: this cannot listen.
pub fn player(rate: u32, channels: u8) -> Result<Player> {
    let (_, f) = call(json!({ "call": "play", "rate": rate, "channels": channels }))?;
    f.map(Player).ok_or_else(|| Error::new("The speakers did not open.", "Check the sound in Settings."))
}

fn lost(e: std::io::Error) -> Error {
    Error::new(format!("The sound stopped: {e}."), "Open it again.")
}

impl Player {
    pub fn play(&mut self, samples: &[i16]) -> Result<()> {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.0.write_all(&bytes).map_err(lost)
    }
}

/// Plays a .wav file (16 bit) and comes back when it is written.
pub fn play_wav(wav: &[u8]) -> Result<()> {
    let bad = || Error::new("This is not a 16 bit .wav file.", "Save the sound as WAV, 16 bit PCM.");
    let word = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    if wav.get(..4) != Some(b"RIFF") || wav.get(8..12) != Some(b"WAVE") {
        return Err(bad());
    }
    let (mut at, mut kind) = (12, None);
    while let (Some(name), Some(len)) = (wav.get(at..at + 4), word(at + 4)) {
        let body = &wav[at + 8..(at + 8).saturating_add(len as usize).min(wav.len())];
        if name == b"fmt " && body.len() >= 16 {
            let half = |i: usize| u16::from_le_bytes([body[i], body[i + 1]]);
            if half(0) != 1 && half(0) != 0xfffe || half(14) != 16 {
                return Err(bad());
            }
            kind = Some((half(2) as u8, word(at + 12).ok_or_else(bad)?));
        } else if name == b"data" {
            let (channels, rate) = kind.ok_or_else(bad)?;
            return player(rate, channels)?.0.write_all(body).map_err(lost);
        }
        at = at.saturating_add(8 + len as usize + (len as usize & 1));
    }
    Err(bad())
}

/// What the microphone hears.
pub struct Microphone(File);

/// Asks the user the first time; `None` if they do not allow it.
pub fn microphone(rate: u32) -> Result<Option<Microphone>> {
    Ok(call(json!({ "call": "record", "rate": rate, "channels": 1 }))?.1.map(Microphone))
}

impl Microphone {
    /// Waits for the next samples and fills the whole slice.
    pub fn listen(&mut self, into: &mut [i16]) -> Result<()> {
        let mut bytes = vec![0; into.len() * 2];
        self.0.read_exact(&mut bytes).map_err(lost)?;
        for (s, b) in into.iter_mut().zip(bytes.chunks_exact(2)) {
            *s = i16::from_le_bytes([b[0], b[1]]);
        }
        Ok(())
    }
}
