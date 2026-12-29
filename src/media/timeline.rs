// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
//! The encoder sees exactly one packet per accepted screen update. Give each
//! packet its real display duration, including pauses and the final still.
//! This module only handles the single-track, no-B-frame files we generate.
use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use crate::settings::RecordingFormat;

pub const TIMESCALE: u32 = 6000;

pub struct Timeline {
    fps: u32,
    slots: Vec<u64>,
}

impl Timeline {
    pub fn new(fps: u32) -> Self {
        Self {
            fps,
            slots: Vec::new(),
        }
    }
    fn slot(&self, elapsed: Duration) -> u64 {
        ((elapsed.as_nanos() * self.fps as u128 + 500_000_000) / 1_000_000_000) as u64
    }

    // Both the display and the encoder have independent clocks. Accept one
    // genuine sample within a sub-frame tolerance of each target instant.
    // A missing interval is left empty, never filled with a copy.
    pub fn due(&self, elapsed: Duration) -> bool {
        self.slots.last().is_none_or(|&last| {
            elapsed.as_nanos() * u128::from(self.fps)
                >= u128::from(last) * 1_000_000_000 + 200_000_000
        })
    }

    pub fn push(&mut self, elapsed: Duration) -> u64 {
        let nearest = self.slot(elapsed);
        let pos = match self.slots.last() {
            Some(&last)
                if elapsed.as_nanos() * u128::from(self.fps)
                    < u128::from(last) * 1_000_000_000 + 1_900_000_000 =>
            {
                last + 1
            }
            _ => nearest,
        };
        self.slots.push(pos);
        pos
    }
    /// Count only submitted samples from the previous complete second.
    pub fn measured_rate(&self, second: u64) -> usize {
        let end = second * u64::from(self.fps);
        let start = end.saturating_sub(u64::from(self.fps));
        self.slots.partition_point(|&slot| slot < end)
            - self.slots.partition_point(|&slot| slot < start)
    }

    pub fn end_slot(&self, elapsed: Duration) -> io::Result<u64> {
        let last = *self.slots.last().ok_or_else(invalid)?;
        Ok(self.slot(elapsed).max(last + 1))
    }

    pub fn finish(
        &mut self,
        path: &Path,
        format: RecordingFormat,
        elapsed: Duration,
    ) -> io::Result<()> {
        self.slots.push(self.end_slot(elapsed)?);
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;
        if format == RecordingFormat::Gif {
            self.set_gif_delays(&mut file)
        } else {
            self.set_video_durations(&mut file)
        }
    }

    fn runs(&self) -> io::Result<Vec<(u32, u32)>> {
        let mut runs = Vec::new();
        for pair in self.slots.windows(2) {
            // Round absolute positions, not the period. Non-divisors such
            // as 59 Hz must not accumulate an A/V drift on long captures.
            let hz = u64::from(self.fps);
            let time = |slot: u64| (slot * u64::from(TIMESCALE) + hz / 2) / hz;
            let ticks = u32::try_from(time(pair[1]) - time(pair[0])).map_err(|_| invalid())?;
            match runs.last_mut() {
                Some((n, previous)) if *previous == ticks => *n += 1,
                _ => runs.push((1, ticks)),
            }
        }
        Ok(runs)
    }

    fn set_video_durations(&self, file: &mut std::fs::File) -> io::Result<()> {
        // FFmpeg writes the index last. Expanding it never moves the encoded video.
        let end = file.metadata()?.len();
        let mut pos = 0;
        loop {
            let mut header = [0u8; 8];
            file.seek(SeekFrom::Start(pos))?;
            file.read_exact(&mut header)?;
            let mut size = u64::from(word(&header, 0)?);
            if &header[4..] == b"moov" {
                if size < 8 || pos + size != end {
                    return Err(invalid());
                }
                break;
            }
            if size == 1 {
                file.read_exact(&mut header)?;
                size = u64::from_be_bytes(header);
            }
            if size < 8 || size > end - pos {
                return Err(invalid());
            }
            pos += size;
        }
        let mut index = Vec::new();
        file.seek(SeekFrom::Start(pos))?;
        file.read_to_end(&mut index)?;
        let moov = 0;
        let trak = child(&index, moov, b"trak")?;
        let mdia = child(&index, trak, b"mdia")?;
        let minf = child(&index, mdia, b"minf")?;
        let stbl = child(&index, minf, b"stbl")?;
        let stts = child(&index, stbl, b"stts")?;
        let stsz = child(&index, stbl, b"stsz")?;
        if word(&index, stsz + 16)? as usize != self.slots.len() - 1
            || child(&index, stbl, b"ctts").is_ok()
            || child(&index, trak, b"edts").is_ok()
        {
            return Err(invalid());
        }
        let mvhd = child(&index, moov, b"mvhd")?;
        let tkhd = child(&index, trak, b"tkhd")?;
        let mdhd = child(&index, mdia, b"mdhd")?;
        let media_scale = word(&index, mdhd + time_position(&index, mdhd)?)?;
        if media_scale != TIMESCALE {
            return Err(invalid());
        }
        let runs = self.runs()?;
        let ticks = runs
            .iter()
            .map(|&(n, len)| u64::from(n) * u64::from(len))
            .sum::<u64>();
        let movie_scale = word(&index, mvhd + time_position(&index, mvhd)?)?;
        let movie_ticks = (ticks * u64::from(movie_scale)).div_ceil(u64::from(TIMESCALE));
        for (at, skip, duration) in [
            (mdhd, 4, ticks),
            (mvhd, 4, movie_ticks),
            (tkhd, 8, movie_ticks),
        ] {
            let offset = at + time_position(&index, at)? + skip;
            if index[at + 8] == 1 {
                index[offset..offset + 8].copy_from_slice(&duration.to_be_bytes());
            } else {
                write_word(&mut index, offset, duration)?;
            }
        }
        let old = word(&index, stts)? as usize;
        let mut new = Vec::with_capacity(16 + runs.len() * 8);
        new.extend_from_slice(&((16 + runs.len() * 8) as u32).to_be_bytes());
        new.extend_from_slice(b"stts\0\0\0\0");
        new.extend_from_slice(&(runs.len() as u32).to_be_bytes());
        for (n, duration) in runs {
            new.extend_from_slice(&n.to_be_bytes());
            new.extend_from_slice(&duration.to_be_bytes());
        }
        for at in [moov, trak, mdia, minf, stbl] {
            let len = word(&index, at)? as usize + new.len() - old;
            write_word(&mut index, at, len as u64)?;
        }
        index.splice(stts..stts + old, new);
        file.seek(SeekFrom::Start(pos))?;
        file.write_all(&index)?;
        file.set_len(pos + index.len() as u64)
    }

    fn set_gif_delays(&self, file: &mut std::fs::File) -> io::Result<()> {
        let byte = |f: &mut std::fs::File| -> io::Result<u8> {
            let mut b = [0];
            f.read_exact(&mut b)?;
            Ok(b[0])
        };
        let palette = |packed: u8| {
            if packed & 128 != 0 {
                6i64 << (packed & 7)
            } else {
                0
            }
        };
        file.seek(SeekFrom::Start(10))?;
        let packed = byte(file)?;
        file.seek(SeekFrom::Current(2 + palette(packed)))?;
        let mut index = 0;
        loop {
            match byte(file)? {
                0x3b => break,
                0x2c => {
                    file.seek(SeekFrom::Current(8))?;
                    let packed = byte(file)?;
                    file.seek(SeekFrom::Current(palette(packed) + 1))?;
                }
                0x21 => {
                    if byte(file)? == 0xf9 {
                        if byte(file)? != 4 || index + 1 >= self.slots.len() {
                            return Err(invalid());
                        }
                        file.seek(SeekFrom::Current(1))?;
                        // Round cumulative positions rather than each delay independently.
                        let cs = |i: usize| {
                            (self.slots[i] * 100 + self.fps as u64 / 2) / self.fps as u64
                        };
                        let delay = (cs(index + 1) - cs(index)).clamp(1, 65535) as u16;
                        file.write_all(&delay.to_le_bytes())?;
                        file.seek(SeekFrom::Current(2))?;
                        index += 1;
                        continue;
                    }
                }
                _ => return Err(invalid()),
            }
            // Skip length-prefixed extension or image data, never scan compressed pixels.
            loop {
                let bytes = byte(file)?;
                if bytes == 0 {
                    break;
                }
                file.seek(SeekFrom::Current(i64::from(bytes)))?;
            }
        }
        if index + 1 != self.slots.len() {
            return Err(invalid());
        }
        Ok(())
    }
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "Unexpected encoded frame table")
}
fn word(buf: &[u8], at: usize) -> io::Result<u32> {
    Ok(u32::from_be_bytes(
        buf.get(at..at + 4).ok_or_else(invalid)?.try_into().unwrap(),
    ))
}
fn write_word(buf: &mut [u8], at: usize, value: u64) -> io::Result<()> {
    let value = u32::try_from(value).map_err(|_| invalid())?;
    buf.get_mut(at..at + 4)
        .ok_or_else(invalid)?
        .copy_from_slice(&value.to_be_bytes());
    Ok(())
}
fn time_position(buf: &[u8], at: usize) -> io::Result<usize> {
    match buf.get(at + 8) {
        Some(0) => Ok(20),
        Some(1) => Ok(28),
        _ => Err(invalid()),
    }
}
fn child(buf: &[u8], parent: usize, kind: &[u8; 4]) -> io::Result<usize> {
    let end = parent + word(buf, parent)? as usize;
    let mut at = parent + 8;
    while at + 8 <= end {
        let size = word(buf, at)? as usize;
        if size < 8 || at + size > end {
            return Err(invalid());
        }
        if buf.get(at + 4..at + 8) == Some(kind) {
            return Ok(at);
        }
        at += size;
    }
    Err(invalid())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_periods_preserve_total_duration() {
        let mut track = Timeline::new(59);
        track.slots = (0..=59 * 180).collect();
        let ticks: u64 = track
            .runs()
            .unwrap()
            .iter()
            .map(|&(n, d)| n as u64 * d as u64)
            .sum();
        assert_eq!(ticks, 180 * TIMESCALE as u64);
    }
    #[test]
    fn sixty_hz_does_not_invent_samples_or_shorten_pauses() {
        let mut clock = Timeline::new(60);
        for tick in 0..120 {
            let time = Duration::from_secs_f64(tick as f64 / 120.);
            if clock.due(time) {
                clock.push(time);
            }
        }
        assert_eq!(clock.slots, (0..=60).collect::<Vec<u64>>());
        clock.push(Duration::from_secs(2));
        assert_eq!(clock.runs().unwrap(), vec![(60, 100), (1, 6000)]);
        let mut slow = Timeline::new(60);
        for tick in 0..40 {
            let time = Duration::from_millis(25 * tick);
            assert!(slow.due(time));
            slow.push(time);
        }
        assert_eq!(slow.slots.len(), 40);
        assert_eq!(clock.measured_rate(1), 60);
        assert_eq!(slow.measured_rate(1), 40);
        assert_eq!(slow.measured_rate(2), 0);
        slow.push(Duration::from_secs(2));
        assert_eq!(slow.runs().unwrap().last().unwrap().1, 6200);
    }
}
