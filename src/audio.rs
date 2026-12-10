use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use rustysynth::{MidiFile, MidiFileSequencer, SoundFont, Synthesizer, SynthesizerSettings};

use crate::config;

static SC55_SF2_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/SC-55 SoundFont v1.2b.sf2"
));

/// Clamp a script-supplied float, substituting `default` for NaN/Inf.
fn clamp_finite(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

/// Open a regular file and read at most `limit` bytes. Rejects devices, pipes,
/// and oversized files so a script cannot turn a path into an unbounded read.
fn read_file_capped(path: &str, what: &str, limit: u64) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|e| format!("cannot open {what} '{}': {}", path, e))?;
    let meta = file
        .metadata()
        .map_err(|e| format!("cannot open {what} '{}': {}", path, e))?;
    if !meta.is_file() {
        return Err(format!("cannot open {what} '{}': not a regular file", path));
    }
    if meta.len() > limit {
        return Err(format!(
            "{what} '{}' is too large (limit {} bytes)",
            path, limit
        ));
    }

    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read {what} '{}': {}", path, e))?;
    if bytes.len() as u64 > limit {
        return Err(format!(
            "{what} '{}' is too large (limit {} bytes)",
            path, limit
        ));
    }
    Ok(bytes)
}

/// Minimal structural validation before handing a MIDI file to rustysynth.
/// In particular, a track length that runs past the end of the file would make
/// the parser allocate an absurd buffer (or compute an out-of-range length).
fn validate_midi_chunks(data: &[u8]) -> Result<(), String> {
    if data.len() < 14 || &data[0..4] != b"MThd" {
        return Err("missing MThd header".into());
    }
    let header_len = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if header_len != 6 || data.len() < 8 + header_len {
        return Err("invalid header length".into());
    }
    let format = u16::from_be_bytes([data[8], data[9]]);
    if format > 1 {
        return Err(format!("unsupported format {format}"));
    }
    let tracks = i16::from_be_bytes([data[10], data[11]]);
    if !(0..=1024).contains(&tracks) {
        return Err("invalid track count".into());
    }
    let mut pos = 8 + header_len;
    for _ in 0..tracks {
        if data.len() < pos + 8 {
            return Err("truncated track header".into());
        }
        if &data[pos..pos + 4] != b"MTrk" {
            return Err("expected MTrk chunk".into());
        }
        let len = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        pos += 8;
        if len > data.len() - pos {
            return Err("track length exceeds file".into());
        }
        validate_track_events(&data[pos..pos + len])?;
        pos += len;
    }
    Ok(())
}

/// Read a MIDI variable-length quantity (at most four bytes).
fn read_vlq(data: &[u8], pos: &mut usize) -> Result<usize, String> {
    let mut value = 0usize;
    for count in 0..4 {
        let byte = *data
            .get(*pos)
            .ok_or_else(|| "truncated variable-length value".to_string())?;
        *pos += 1;
        value = (value << 7) | (byte & 0x7f) as usize;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
        if count == 3 {
            return Err("variable-length value is too long".into());
        }
    }
    Err("variable-length value is too long".into())
}

/// Walk a track's events, checking that every declared length stays inside the
/// track. rustysynth allocates a buffer for these lengths before reading, so a
/// crafted file could otherwise request a multi-hundred-megabyte allocation.
/// Mirrors rustysynth's event walk closely enough to accept normal files.
fn validate_track_events(track: &[u8]) -> Result<(), String> {
    let mut pos = 0usize;
    let mut last_status = 0u8;

    while pos < track.len() {
        let _delta = read_vlq(track, &mut pos)?;
        let status = *track
            .get(pos)
            .ok_or_else(|| "truncated event".to_string())?;
        pos += 1;

        if status & 0x80 == 0 {
            // Running status: this byte is data1.
            let command = last_status & 0xf0;
            if last_status == 0 {
                return Err("running status without a channel message".into());
            }
            if command != 0xc0 && command != 0xd0 {
                if pos >= track.len() {
                    return Err("truncated event".into());
                }
                pos += 1;
            }
            continue;
        }

        last_status = status;
        match status {
            0xf0 | 0xf7 => {
                let len = read_vlq(track, &mut pos)?;
                if len > track.len() - pos {
                    return Err("event data exceeds track".into());
                }
                pos += len;
            }
            0xff => {
                let kind = *track
                    .get(pos)
                    .ok_or_else(|| "truncated meta event".to_string())?;
                pos += 1;
                if kind == 0x2f {
                    // End of track: rustysynth ignores anything after it.
                    return Ok(());
                }
                let len = read_vlq(track, &mut pos)?;
                if len > track.len() - pos {
                    return Err("meta event data exceeds track".into());
                }
                pos += len;
            }
            status if status & 0xf0 == 0xc0 || status & 0xf0 == 0xd0 => {
                if pos >= track.len() {
                    return Err("truncated event".into());
                }
                pos += 1;
            }
            _ => {
                if pos + 1 >= track.len() {
                    return Err("truncated event".into());
                }
                pos += 2;
            }
        }
    }
    Ok(())
}

fn decode_sound(bytes: &[u8], label: &str) -> Result<Decoder<std::io::Cursor<Vec<u8>>>, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Decoder::new(std::io::Cursor::new(bytes.to_vec()))
    }))
    .map_err(|_| format!("cannot decode sound '{}': decoder panicked", label))?
    .map_err(|e| format!("cannot decode sound '{}': {}", label, e))
}

struct MusicSource {
    sequencer: MidiFileSequencer,
    sample_rate: u32,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    len: usize,
    looping: bool,
    tempo: Arc<AtomicU32>, // stored as f32 bits
    playing: Arc<AtomicBool>,
}

impl MusicSource {
    fn new(
        sound_font: Arc<SoundFont>,
        midi_file: Arc<MidiFile>,
        sample_rate: u32,
        looping: bool,
    ) -> Self {
        let mut settings = SynthesizerSettings::new(sample_rate as i32);
        settings.enable_reverb_and_chorus = true;
        let synth = Synthesizer::new(&sound_font, &settings).expect("synthesizer");
        let mut sequencer = MidiFileSequencer::new(synth);
        sequencer.play(&midi_file, looping);

        let chunk_frames = config::AUDIO_CHUNK_FRAMES;
        let mut src = Self {
            sequencer,
            sample_rate,
            buf_l: vec![0.0; chunk_frames],
            buf_r: vec![0.0; chunk_frames],
            pos: 0,
            len: 0,
            looping,
            tempo: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            playing: Arc::new(AtomicBool::new(true)),
        };
        src.refill();
        src
    }

    fn refill(&mut self) {
        let chunk = self.buf_l.len();
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        if self.playing.load(Ordering::Relaxed) {
            let tempo_bits = self.tempo.load(Ordering::Relaxed);
            let tempo = f32::from_bits(tempo_bits).clamp(config::MIN_TEMPO, config::MAX_TEMPO);
            let _ = tempo;
            self.sequencer
                .render(&mut self.buf_l[..chunk], &mut self.buf_r[..chunk]);
        }
        self.pos = 0;
        self.len = chunk;
    }
}

impl Iterator for MusicSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if !self.playing.load(Ordering::Relaxed) {
            return Some(0.0);
        }
        if self.pos >= self.len * 2 {
            if !self.looping && self.sequencer.end_of_sequence() {
                return None;
            }
            self.refill();
        }
        let frame_idx = self.pos / 2;
        let sample = if self.pos % 2 == 0 {
            self.buf_l[frame_idx]
        } else {
            self.buf_r[frame_idx]
        };
        self.pos += 1;
        Some(sample)
    }
}

impl Source for MusicSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        2
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

struct LoadedSample {
    bytes: Arc<Vec<u8>>,
}

struct ActiveVoice {
    sink: Sink,
}

struct AudioInner {
    _stream: OutputStream,
    stream_handle: OutputStreamHandle,
    sound_font: Option<Arc<SoundFont>>,
    loaded_midi: Option<Arc<MidiFile>>,
    music_loop: bool,
    music_tempo: f32,
    music_volume: f32,
    music_playing: bool,
    music_sink: Option<Sink>,
    music_tempo_atomic: Arc<AtomicU32>,
    music_playing_atomic: Arc<AtomicBool>,
    samples: HashMap<u32, LoadedSample>,
    next_sample_id: u32,
    voices: HashMap<u32, ActiveVoice>,
    next_voice_id: u32,
}

pub struct AudioEngine {
    inner: Mutex<Option<AudioInner>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let inner = match OutputStream::try_default() {
            Ok((stream, stream_handle)) => {
                let mut cursor = std::io::Cursor::new(SC55_SF2_BYTES);
                let sound_font = match SoundFont::new(&mut cursor) {
                    Ok(sf) => Some(Arc::new(sf)),
                    Err(e) => {
                        eprintln!("warning: could not load SC-55 soundfont: {}", e);
                        None
                    }
                };
                Some(AudioInner {
                    _stream: stream,
                    stream_handle,
                    sound_font,
                    loaded_midi: None,
                    music_loop: config::DEFAULT_MUSIC_LOOP,
                    music_tempo: config::DEFAULT_MUSIC_TEMPO,
                    music_volume: config::DEFAULT_MUSIC_VOLUME,
                    music_playing: false,
                    music_sink: None,
                    music_tempo_atomic: Arc::new(AtomicU32::new(
                        config::DEFAULT_MUSIC_TEMPO.to_bits(),
                    )),
                    music_playing_atomic: Arc::new(AtomicBool::new(false)),
                    samples: HashMap::new(),
                    next_sample_id: 1,
                    voices: HashMap::new(),
                    next_voice_id: 1,
                })
            }
            Err(e) => {
                eprintln!("warning: audio unavailable ({})", e);
                None
            }
        };
        Self {
            inner: Mutex::new(inner),
        }
    }

    // ── Music (.mid) ──

    pub fn music_load(&self, path: &str) -> Result<(), String> {
        {
            let guard = self.inner.lock().unwrap();
            if guard.is_none() {
                return Ok(());
            }
        }

        let data = read_file_capped(path, "music", config::MAX_MUSIC_FILE_BYTES)?;
        validate_midi_chunks(&data)?;
        // rustysynth can panic on malformed/empty files (and allocates based on
        // declared lengths), so treat a parser panic as a normal load error.
        let midi = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            MidiFile::new(&mut std::io::Cursor::new(&data))
        }))
        .map_err(|_| format!("invalid music file '{}': parser panicked", path))?
        .map_err(|e| format!("invalid music file '{}': {}", path, e))?;

        let mut guard = self.inner.lock().unwrap();
        if let Some(inner) = guard.as_mut() {
            inner.loaded_midi = Some(Arc::new(midi));
        }
        Ok(())
    }

    fn rebuild_music_sink(inner: &mut AudioInner) -> Result<(), String> {
        if let Some(old) = inner.music_sink.take() {
            old.stop();
        }
        let Some(sf) = inner.sound_font.clone() else {
            return Err("no soundfont loaded".into());
        };
        let Some(midi) = inner.loaded_midi.clone() else {
            return Err("no music loaded; call music.load(path) first".into());
        };
        let sink =
            Sink::try_new(&inner.stream_handle).map_err(|e| format!("audio sink error: {}", e))?;
        sink.set_volume(inner.music_volume);

        inner.music_playing_atomic.store(true, Ordering::Relaxed);
        inner
            .music_tempo_atomic
            .store(inner.music_tempo.to_bits(), Ordering::Relaxed);

        // An empty or malformed song can panic inside rustysynth when looping
        // is enabled; surface that as a normal API error instead of aborting.
        let looping = inner.music_loop;
        let src = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            MusicSource::new(sf, midi, config::AUDIO_SAMPLE_RATE, looping)
        })) {
            Ok(src) => src,
            Err(_) => {
                inner.music_playing_atomic.store(false, Ordering::Relaxed);
                return Err("cannot play this music file".into());
            }
        };
        inner.music_tempo_atomic = src.tempo.clone();
        inner.music_playing_atomic = src.playing.clone();
        sink.append(src);
        sink.play();
        inner.music_sink = Some(sink);
        Ok(())
    }

    pub fn music_play(&self) -> Result<(), String> {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return Ok(());
        };
        if inner.music_sink.is_none() {
            Self::rebuild_music_sink(inner)?;
        } else if let Some(sink) = inner.music_sink.as_ref() {
            inner.music_playing_atomic.store(true, Ordering::Relaxed);
            sink.play();
        }
        inner.music_playing = true;
        Ok(())
    }

    pub fn music_pause(&self) {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.music_playing = false;
        inner.music_playing_atomic.store(false, Ordering::Relaxed);
        if let Some(sink) = inner.music_sink.as_ref() {
            sink.pause();
        }
    }

    pub fn music_stop(&self) {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.music_playing = false;
        inner.music_playing_atomic.store(false, Ordering::Relaxed);
        if let Some(sink) = inner.music_sink.take() {
            sink.stop();
        }
    }

    pub fn music_loop(&self, enabled: bool) {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.music_loop = enabled;
        if inner.music_playing && inner.loaded_midi.is_some() {
            let _ = Self::rebuild_music_sink(inner);
        }
    }

    pub fn music_tempo(&self, tempo: f32) {
        let t = clamp_finite(
            tempo,
            config::MIN_TEMPO,
            config::MAX_TEMPO,
            config::DEFAULT_MUSIC_TEMPO,
        );
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.music_tempo = t;
        inner
            .music_tempo_atomic
            .store(t.to_bits(), Ordering::Relaxed);
        if let Some(sink) = inner.music_sink.as_ref() {
            sink.set_speed(t);
        }
    }

    pub fn music_volume(&self, vol: f32) {
        let v = clamp_finite(
            vol,
            config::MIN_SOUND_VOLUME,
            config::MAX_SOUND_VOLUME,
            config::DEFAULT_MUSIC_VOLUME,
        );
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.music_volume = v;
        if let Some(sink) = inner.music_sink.as_ref() {
            sink.set_volume(v);
        }
    }

    pub fn music_playing(&self) -> bool {
        let guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_ref() else {
            return false;
        };
        inner.music_playing
            && inner
                .music_sink
                .as_ref()
                .map(|s| !s.empty())
                .unwrap_or(false)
    }

    // ── Sound effects & recorder samples ──

    pub fn sound_load(&self, path: &str) -> Result<u32, String> {
        let bytes = read_file_capped(path, "sound", config::MAX_SOUND_FILE_BYTES)?;
        // Validate decode early so bad files fail cleanly at load time.
        decode_sound(&bytes, path)?;

        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            let id = 1;
            return Ok(id);
        };
        let id = inner.next_sample_id;
        inner.next_sample_id += 1;
        inner.samples.insert(
            id,
            LoadedSample {
                bytes: Arc::new(bytes),
            },
        );
        Ok(id)
    }

    pub fn sound_play(&self, sample_id: u32, volume: f32, pitch: f32) -> Result<(), String> {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return Ok(());
        };
        let Some(sample) = inner.samples.get(&sample_id) else {
            return Err(format!("unknown sound id {}", sample_id));
        };
        let label = format!("sound {}", sample_id);
        let decoder = decode_sound(sample.bytes.as_slice(), &label)?;
        let sink =
            Sink::try_new(&inner.stream_handle).map_err(|e| format!("audio sink error: {}", e))?;
        sink.set_volume(clamp_finite(
            volume,
            config::MIN_SOUND_VOLUME,
            config::MAX_SOUND_VOLUME,
            config::DEFAULT_SOUND_VOLUME,
        ));
        sink.set_speed(clamp_finite(
            pitch,
            config::MIN_SOUND_PITCH,
            config::MAX_SOUND_PITCH,
            config::DEFAULT_SOUND_PITCH,
        ));
        sink.append(decoder);
        sink.play();
        sink.detach();
        Ok(())
    }

    pub fn sound_start(
        &self,
        sample_id: u32,
        volume: f32,
        pitch: f32,
        looping: bool,
    ) -> Result<u32, String> {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return Ok(0);
        };
        let Some(sample) = inner.samples.get(&sample_id) else {
            return Err(format!("unknown sound id {}", sample_id));
        };
        let label = format!("sound {}", sample_id);
        let decoder = decode_sound(sample.bytes.as_slice(), &label)?;
        let sink =
            Sink::try_new(&inner.stream_handle).map_err(|e| format!("audio sink error: {}", e))?;
        sink.set_volume(clamp_finite(
            volume,
            config::MIN_SOUND_VOLUME,
            config::MAX_SOUND_VOLUME,
            config::DEFAULT_SOUND_VOLUME,
        ));
        sink.set_speed(clamp_finite(
            pitch,
            config::MIN_SOUND_PITCH,
            config::MAX_SOUND_PITCH,
            config::DEFAULT_SOUND_PITCH,
        ));

        if looping {
            sink.append(decoder.repeat_infinite());
        } else {
            sink.append(decoder);
        }
        sink.play();

        let voice_id = inner.next_voice_id;
        inner.next_voice_id += 1;
        inner.voices.insert(voice_id, ActiveVoice { sink });
        Ok(voice_id)
    }

    pub fn sound_pitch(&self, voice_id: u32, pitch: f32) {
        let guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_ref() else {
            return;
        };
        if let Some(v) = inner.voices.get(&voice_id) {
            v.sink.set_speed(clamp_finite(
                pitch,
                config::MIN_SOUND_PITCH,
                config::MAX_SOUND_PITCH,
                config::DEFAULT_SOUND_PITCH,
            ));
        }
    }

    pub fn sound_volume(&self, voice_id: u32, volume: f32) {
        let guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_ref() else {
            return;
        };
        if let Some(v) = inner.voices.get(&voice_id) {
            v.sink.set_volume(clamp_finite(
                volume,
                config::MIN_SOUND_VOLUME,
                config::MAX_SOUND_VOLUME,
                config::DEFAULT_SOUND_VOLUME,
            ));
        }
    }

    pub fn sound_stop(&self, voice_id: Option<u32>) {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        match voice_id {
            Some(id) => {
                if let Some(v) = inner.voices.remove(&id) {
                    v.sink.stop();
                }
            }
            None => {
                for (_, v) in inner.voices.drain() {
                    v.sink.stop();
                }
            }
        }
    }

    pub fn play_note(&self, freq: f32, duration: f32, volume: f32) {
        if !freq.is_finite() || freq <= 0.0 {
            return;
        }
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        let sr = config::AUDIO_SAMPLE_RATE;
        let duration = clamp_finite(
            duration,
            config::MIN_NOTE_DURATION,
            config::MAX_NOTE_DURATION,
            config::DEFAULT_NOTE_DURATION,
        );
        let volume = clamp_finite(
            volume,
            config::MIN_SOUND_VOLUME,
            config::MAX_NOTE_VOLUME,
            config::DEFAULT_SOUND_VOLUME,
        );
        let attack = config::NOTE_ATTACK;
        let n = (sr as f32 * duration) as usize;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let env = if t < attack {
                t / attack
            } else {
                (1.0 - (t - attack) / (duration - attack)).max(0.0)
            };
            let v = (t * freq * 2.0 * std::f32::consts::PI).sin() * env * volume;
            samples.push(v);
        }
        let src = rodio::buffer::SamplesBuffer::new(1, sr, samples);
        let sink = match Sink::try_new(&inner.stream_handle) {
            Ok(s) => s,
            Err(_) => return,
        };
        sink.set_volume(volume.clamp(config::MIN_SOUND_VOLUME, config::MAX_SOUND_VOLUME));
        sink.append(src);
        sink.play();
        sink.detach();
    }

    pub fn stop_all(&self) {
        self.music_stop();
        self.sound_stop(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_non_regular_sound_paths_are_rejected() {
        let engine = AudioEngine::new();
        assert!(engine.sound_load("this-file-does-not-exist.wav").is_err());
        #[cfg(unix)]
        assert!(engine.sound_load("/dev/zero").is_err());
    }

    #[test]
    fn midi_chunk_validation_rejects_bad_lengths() {
        let mut data = b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x00\x60".to_vec();
        data.extend_from_slice(b"MTrk\xff\xff\xff\xff");
        assert!(validate_midi_chunks(&data).is_err());

        let empty = b"MThd\x00\x00\x00\x06\x00\x00\x00\x00\x00\x60";
        assert!(validate_midi_chunks(empty).is_ok());
    }

    #[test]
    fn bundled_midi_files_pass_validation() {
        assert!(validate_midi_chunks(include_bytes!("../assets/my song.mid")).is_ok());
        assert!(validate_midi_chunks(include_bytes!("../examples/my song.mid")).is_ok());
    }

    #[test]
    fn oversized_event_lengths_are_rejected() {
        let mut data = b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x00\x60".to_vec();
        let mut track = vec![0x00, 0xFF, 0x01]; // delta 0, text meta event
        track.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0x7F]); // length 0x0FFFFFFF
        data.extend_from_slice(b"MTrk");
        data.extend_from_slice(&(track.len() as u32).to_be_bytes());
        data.extend_from_slice(&track);
        assert!(validate_midi_chunks(&data).is_err());
    }
}
