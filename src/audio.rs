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

/// Optional attack/release envelope for `playnote` (API version 2).
///
/// `attack` is the fade-in time and `release` the fade-out time, both in
/// seconds. A missing release falls back to the rest of the note, so the
/// historical linear fade is preserved.
#[derive(Clone, Copy, Debug)]
pub struct NoteEnvelope {
    pub attack: f32,
    pub release: Option<f32>,
}

/// Amplitude of a synthesized note at `t` seconds, holding full volume between
/// the attack and the release and reaching zero at the end of `duration`.
fn note_envelope(t: f32, duration: f32, attack: f32, release: f32) -> f32 {
    if attack > 0.0 && t < attack {
        return (t / attack).clamp(0.0, 1.0);
    }
    let release_start = (duration - release).max(attack);
    if t < release_start {
        return 1.0;
    }
    if release <= 0.0 {
        return 0.0;
    }
    ((duration - t) / (duration - release_start)).clamp(0.0, 1.0)
}

fn effective_music_volume(inner: &AudioInner) -> f32 {
    (inner.music_volume * inner.master_music_volume)
        .clamp(config::MIN_SOUND_VOLUME, config::MAX_SOUND_VOLUME)
}

fn effective_sfx_volume(base: f32, master: f32) -> f32 {
    (base * master).clamp(config::MIN_SOUND_VOLUME, config::MAX_SOUND_VOLUME)
}

/// Trim, drop empties, deduplicate, and sort device names for a stable popup.
fn unique_device_names(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for name in names {
        let name = name.trim().to_string();
        if !name.is_empty() && !result.contains(&name) {
            result.push(name);
        }
    }
    result.sort();
    result
}

fn msg(key: &str, args: &[(&str, &str)]) -> String {
    crate::i18n::script_locale().error(key, args)
}

/// Open a regular file and read at most `limit` bytes. Rejects devices, pipes,
/// and oversized files so a script cannot turn a path into an unbounded read.
fn read_file_capped(path: &str, what: &str, limit: u64) -> Result<Vec<u8>, String> {
    let open_error = |e: std::io::Error| {
        msg(
            "audio.open",
            &[("what", what), ("path", path), ("detail", &e.to_string())],
        )
    };
    let too_large = || {
        msg(
            "audio.too_large",
            &[
                ("what", what),
                ("path", path),
                ("limit", &limit.to_string()),
            ],
        )
    };
    let file = File::open(path).map_err(open_error)?;
    let meta = file.metadata().map_err(|e| {
        msg(
            "audio.open",
            &[("what", what), ("path", path), ("detail", &e.to_string())],
        )
    })?;
    if !meta.is_file() {
        return Err(msg("audio.not_regular", &[("what", what), ("path", path)]));
    }
    if meta.len() > limit {
        return Err(too_large());
    }

    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(|e| {
        msg(
            "audio.read",
            &[("what", what), ("path", path), ("detail", &e.to_string())],
        )
    })?;
    if bytes.len() as u64 > limit {
        return Err(too_large());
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
    .map_err(|_| msg("audio.decode_panic", &[("label", label)]))?
    .map_err(|e| {
        msg(
            "audio.decode",
            &[("label", label), ("detail", &e.to_string())],
        )
    })
}

/// Build the MIDI synthesizer at unity master volume. `rustysynth` starts its
/// synthesizer at 0.5 for headroom, which left MIDI at half the level of
/// `playnote` and sample playback; Crayon's own script and master volumes
/// already control the mix, so the renderer must not halve it again.
fn new_synthesizer(sound_font: &Arc<SoundFont>, settings: &SynthesizerSettings) -> Synthesizer {
    let mut synth = Synthesizer::new(sound_font, settings).expect("synthesizer");
    synth.set_master_volume(config::MIDI_MASTER_VOLUME);
    synth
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
        let synth = new_synthesizer(&sound_font, &settings);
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
        let sample = if self.pos.is_multiple_of(2) {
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
    /// Script-requested volume before the master volume is applied.
    base_volume: f32,
}

struct AudioInner {
    _stream: OutputStream,
    stream_handle: OutputStreamHandle,
    sound_font: Option<Arc<SoundFont>>,
    loaded_midi: Option<Arc<MidiFile>>,
    music_loop: bool,
    music_tempo: f32,
    music_volume: f32,
    master_music_volume: f32,
    master_sfx_volume: f32,
    device_name: Option<String>,
    music_playing: bool,
    /// True while the sink was paused because the app/window lost focus.
    /// A focus pause keeps the sink (and the playback position) so it can
    /// resume; an explicit `music.pause()` does not set this.
    focus_paused: bool,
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
    /// Create the engine on a named output device (or the system default).
    pub fn new_with_output(device: Option<&str>) -> Self {
        let inner = match Self::open_inner(device, None) {
            Ok(inner) => Some(inner),
            Err(error) => {
                eprintln!("warning: audio unavailable ({error})");
                None
            }
        };
        Self {
            inner: Mutex::new(inner),
        }
    }

    /// Enumerate deduplicated, sorted output device names.
    pub fn output_devices(&self) -> Result<Vec<String>, String> {
        use rodio::cpal::traits::{DeviceTrait, HostTrait};
        let host = rodio::cpal::default_host();
        let devices = host
            .output_devices()
            .map_err(|error| format!("could not list audio devices: {error}"))?;
        let names = devices.filter_map(|device| device.name().ok());
        Ok(unique_device_names(names))
    }

    /// Switch the shared engine to another output device. Returns the device
    /// name actually opened (which is the default when the requested name is
    /// missing or cannot be opened).
    pub fn set_output_device(&self, device: Option<&str>) -> Result<Option<String>, String> {
        let opened = Self::open_output(device)?;
        let actual = opened.2.clone();
        let mut guard = self.inner.lock().unwrap();
        let previous = guard.take();
        *guard = Some(Self::build_inner(opened, previous));
        Ok(actual)
    }

    pub fn current_output_device(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|inner| inner.device_name.clone())
    }

    fn load_sound_font() -> Option<Arc<SoundFont>> {
        let mut cursor = std::io::Cursor::new(SC55_SF2_BYTES);
        match SoundFont::new(&mut cursor) {
            Ok(font) => Some(Arc::new(font)),
            Err(error) => {
                eprintln!("warning: could not load SC-55 soundfont: {error}");
                None
            }
        }
    }

    fn open_inner(
        device: Option<&str>,
        previous: Option<AudioInner>,
    ) -> Result<AudioInner, String> {
        let opened = Self::open_output(device)?;
        Ok(Self::build_inner(opened, previous))
    }

    fn open_output(
        device: Option<&str>,
    ) -> Result<(OutputStream, OutputStreamHandle, Option<String>), String> {
        use rodio::cpal::traits::{DeviceTrait, HostTrait};
        let host = rodio::cpal::default_host();
        if let Some(name) = device {
            let found = host.output_devices().ok().and_then(|mut devices| {
                devices.find(|candidate| candidate.name().ok().as_deref() == Some(name))
            });
            match found {
                Some(found) => match OutputStream::try_from_device(&found) {
                    Ok((stream, handle)) => {
                        return Ok((stream, handle, Some(name.to_string())));
                    }
                    Err(error) => {
                        eprintln!("warning: could not open audio device '{name}': {error}");
                    }
                },
                None => {
                    eprintln!("warning: audio device '{name}' not found; using the system default");
                }
            }
        }
        let (stream, handle) =
            OutputStream::try_default().map_err(|error| format!("audio unavailable: {error}"))?;
        let default_name = host
            .default_output_device()
            .and_then(|device| device.name().ok());
        Ok((stream, handle, default_name))
    }

    fn build_inner(
        (stream, stream_handle, device_name): (OutputStream, OutputStreamHandle, Option<String>),
        previous: Option<AudioInner>,
    ) -> AudioInner {
        let restart_music = previous
            .as_ref()
            .is_some_and(|inner| inner.music_playing && inner.loaded_midi.is_some());
        let (
            sound_font,
            loaded_midi,
            music_loop,
            music_tempo,
            music_volume,
            master_music_volume,
            master_sfx_volume,
            samples,
            next_sample_id,
            next_voice_id,
            focus_paused,
        ) = match previous {
            Some(inner) => (
                inner.sound_font,
                inner.loaded_midi,
                inner.music_loop,
                inner.music_tempo,
                inner.music_volume,
                inner.master_music_volume,
                inner.master_sfx_volume,
                inner.samples,
                inner.next_sample_id,
                inner.next_voice_id,
                inner.focus_paused,
            ),
            None => (
                Self::load_sound_font(),
                None,
                config::DEFAULT_MUSIC_LOOP,
                config::DEFAULT_MUSIC_TEMPO,
                config::DEFAULT_MUSIC_VOLUME,
                config::DEFAULT_MASTER_VOLUME,
                config::DEFAULT_MASTER_VOLUME,
                HashMap::new(),
                1,
                1,
                false,
            ),
        };
        let mut inner = AudioInner {
            _stream: stream,
            stream_handle,
            sound_font,
            loaded_midi,
            music_loop,
            music_tempo,
            music_volume,
            master_music_volume,
            master_sfx_volume,
            device_name,
            music_playing: false,
            focus_paused,
            music_sink: None,
            music_tempo_atomic: Arc::new(AtomicU32::new(music_tempo.to_bits())),
            music_playing_atomic: Arc::new(AtomicBool::new(false)),
            samples,
            next_sample_id,
            voices: HashMap::new(),
            next_voice_id,
        };
        if restart_music {
            let _ = Self::rebuild_music_sink(&mut inner);
        }
        inner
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
        .map_err(|_| msg("audio.invalid_music_panic", &[("path", path)]))?
        .map_err(|e| {
            msg(
                "audio.invalid_music",
                &[("path", path), ("detail", &e.to_string())],
            )
        })?;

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
            return Err(msg("audio.no_soundfont", &[]));
        };
        let Some(midi) = inner.loaded_midi.clone() else {
            return Err(msg("audio.no_music", &[]));
        };
        let sink = Sink::try_new(&inner.stream_handle)
            .map_err(|e| msg("audio.sink", &[("detail", &e.to_string())]))?;
        sink.set_volume(effective_music_volume(inner));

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
                return Err(msg("audio.cannot_play", &[]));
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
        inner.focus_paused = false;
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
        // An explicit pause outranks a focus pause: refocusing must not undo it.
        inner.focus_paused = false;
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
        inner.focus_paused = false;
        inner.music_playing = false;
        inner.music_playing_atomic.store(false, Ordering::Relaxed);
        if let Some(sink) = inner.music_sink.take() {
            sink.stop();
        }
    }

    /// Pause music because the app or window lost focus. Returns true when a
    /// song was actually playing and is now paused; `music_focus_gained()`
    /// resumes it from the same position. An explicit `music.pause()` does not
    /// set this state, so refocusing never undoes a script's own pause.
    pub fn music_focus_lost(&self) -> bool {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return false;
        };
        let audible =
            inner.music_playing && inner.music_sink.as_ref().is_some_and(|sink| !sink.empty());
        if !audible {
            return false;
        }
        inner.focus_paused = true;
        inner.music_playing = false;
        inner.music_playing_atomic.store(false, Ordering::Relaxed);
        if let Some(sink) = inner.music_sink.as_ref() {
            sink.pause();
        }
        true
    }

    /// Resume music paused by `music_focus_lost()`, keeping its position.
    pub fn music_focus_gained(&self) {
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        if !inner.focus_paused {
            return;
        }
        inner.focus_paused = false;
        if inner.music_sink.is_some() {
            inner.music_playing = true;
            inner.music_playing_atomic.store(true, Ordering::Relaxed);
            if let Some(sink) = inner.music_sink.as_ref() {
                sink.play();
            }
        } else if inner.loaded_midi.is_some() {
            // The sink disappeared (for example an output-device rebuild);
            // start the loaded song again rather than staying silent.
            inner.music_playing = true;
            if Self::rebuild_music_sink(inner).is_err() {
                inner.music_playing = false;
            }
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
            sink.set_volume(effective_music_volume(inner));
        }
    }

    pub fn set_master_music_volume(&self, volume: f32) {
        let volume = clamp_finite(
            volume,
            config::MIN_MASTER_VOLUME,
            config::MAX_MASTER_VOLUME,
            config::DEFAULT_MASTER_VOLUME,
        );
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.master_music_volume = volume;
        if let Some(sink) = inner.music_sink.as_ref() {
            sink.set_volume(effective_music_volume(inner));
        }
    }

    pub fn set_master_sfx_volume(&self, volume: f32) {
        let volume = clamp_finite(
            volume,
            config::MIN_MASTER_VOLUME,
            config::MAX_MASTER_VOLUME,
            config::DEFAULT_MASTER_VOLUME,
        );
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.master_sfx_volume = volume;
        for voice in inner.voices.values() {
            voice
                .sink
                .set_volume(effective_sfx_volume(voice.base_volume, volume));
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
            return Err(msg(
                "audio.unknown_sound",
                &[("id", &sample_id.to_string())],
            ));
        };
        let label = format!("sound {}", sample_id);
        let decoder = decode_sound(sample.bytes.as_slice(), &label)?;
        let sink = Sink::try_new(&inner.stream_handle)
            .map_err(|e| msg("audio.sink", &[("detail", &e.to_string())]))?;
        let base = clamp_finite(
            volume,
            config::MIN_SOUND_VOLUME,
            config::MAX_SOUND_VOLUME,
            config::DEFAULT_SOUND_VOLUME,
        );
        sink.set_volume(effective_sfx_volume(base, inner.master_sfx_volume));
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
            return Err(msg(
                "audio.unknown_sound",
                &[("id", &sample_id.to_string())],
            ));
        };
        let label = format!("sound {}", sample_id);
        let decoder = decode_sound(sample.bytes.as_slice(), &label)?;
        let sink = Sink::try_new(&inner.stream_handle)
            .map_err(|e| msg("audio.sink", &[("detail", &e.to_string())]))?;
        let base = clamp_finite(
            volume,
            config::MIN_SOUND_VOLUME,
            config::MAX_SOUND_VOLUME,
            config::DEFAULT_SOUND_VOLUME,
        );
        sink.set_volume(effective_sfx_volume(base, inner.master_sfx_volume));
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
        inner.voices.insert(
            voice_id,
            ActiveVoice {
                sink,
                base_volume: base,
            },
        );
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
        let mut guard = self.inner.lock().unwrap();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        let master = inner.master_sfx_volume;
        if let Some(voice) = inner.voices.get_mut(&voice_id) {
            voice.base_volume = clamp_finite(
                volume,
                config::MIN_SOUND_VOLUME,
                config::MAX_SOUND_VOLUME,
                config::DEFAULT_SOUND_VOLUME,
            );
            voice
                .sink
                .set_volume(effective_sfx_volume(voice.base_volume, master));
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

    pub fn play_note(&self, freq: f32, duration: f32, volume: f32, envelope: Option<NoteEnvelope>) {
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
        let attack = envelope
            .map(|e| e.attack)
            .unwrap_or(config::NOTE_ATTACK)
            .clamp(0.0, duration);
        // Without an explicit release, fade linearly over whatever is left of
        // the note, which is the historical `playnote` shape.
        let release = envelope
            .and_then(|e| e.release)
            .unwrap_or(duration - attack)
            .clamp(0.0, duration);
        let n = (sr as f32 * duration) as usize;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let env = note_envelope(t, duration, attack, release);
            // Amplitude stays at unity here; `volume` is applied once through
            // the sink below, exactly as sample playback does. Baking it into
            // the buffer as well would square the requested volume.
            let v = (t * freq * 2.0 * std::f32::consts::PI).sin() * env;
            samples.push(v);
        }
        let src = rodio::buffer::SamplesBuffer::new(1, sr, samples);
        let sink = match Sink::try_new(&inner.stream_handle) {
            Ok(s) => s,
            Err(_) => return,
        };
        sink.set_volume(effective_sfx_volume(volume, inner.master_sfx_volume));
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
        let engine = AudioEngine::new_with_output(None);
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
    fn note_envelope_attacks_holds_and_releases() {
        // Fade in over 0.1 s, hold, fade out over the last 0.2 s.
        assert!((note_envelope(0.0, 1.0, 0.1, 0.2)).abs() < 1e-6);
        assert!((note_envelope(0.05, 1.0, 0.1, 0.2) - 0.5).abs() < 1e-6);
        assert!((note_envelope(0.5, 1.0, 0.1, 0.2) - 1.0).abs() < 1e-6);
        assert!((note_envelope(0.9, 1.0, 0.1, 0.2) - 0.5).abs() < 1e-6);
        assert!(note_envelope(1.0, 1.0, 0.1, 0.2).abs() < 1e-6);

        // The historical shape fades linearly over the rest of the note.
        assert!((note_envelope(0.5, 1.0, 0.1, 0.9) - 0.5 / 0.9).abs() < 1e-5);
        // No release keeps full volume until the buffer ends.
        assert!((note_envelope(0.9, 1.0, 0.05, 0.0) - 1.0).abs() < 1e-6);
        // An instant attack starts at full volume.
        assert!((note_envelope(0.0, 1.0, 0.0, 0.2) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn master_volumes_multiply_and_clamp() {
        assert!((effective_sfx_volume(0.5, 1.0) - 0.5).abs() < 1e-6);
        assert!((effective_sfx_volume(0.5, 0.5) - 0.25).abs() < 1e-6);
        assert_eq!(effective_sfx_volume(0.5, 0.0), 0.0);
        assert_eq!(effective_sfx_volume(10.0, 1.0), config::MAX_SOUND_VOLUME);
    }

    #[test]
    fn midi_synthesizer_renders_at_unity_master_volume() {
        let font = AudioEngine::load_sound_font().expect("bundled sound font");
        let settings = SynthesizerSettings::new(config::AUDIO_SAMPLE_RATE as i32);
        let synth = new_synthesizer(&font, &settings);
        assert!(
            (synth.get_master_volume() - 1.0).abs() < 1e-6,
            "MIDI must render at unity so it is as loud as playnote and samples"
        );
    }

    #[test]
    fn device_names_are_trimmed_unique_and_sorted() {
        let names = unique_device_names([
            "  B ".to_string(),
            "A".to_string(),
            "B".to_string(),
            "".to_string(),
        ]);
        assert_eq!(names, vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn bundled_midi_file_passes_validation() {
        assert!(validate_midi_chunks(include_bytes!("../assets/my song.mid")).is_ok());
    }

    #[test]
    fn focus_pauses_and_resumes_music() {
        let engine = AudioEngine::new_with_output(None);
        if engine.inner.lock().unwrap().is_none() {
            // Headless CI with no output device: there is no sink to pause.
            return;
        }
        let midi = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/my song.mid");
        engine.music_load(midi).expect("load the bundled MIDI");
        engine.music_volume(0.0); // keep the test silent
        engine.music_loop(true);
        engine.music_play().expect("start music");
        assert!(engine.music_playing(), "music should start");

        assert!(
            engine.music_focus_lost(),
            "focus loss should pause a playing song"
        );
        assert!(!engine.music_playing(), "paused music reports not playing");

        engine.music_focus_gained();
        assert!(
            engine.music_playing(),
            "focus gain should resume the paused song"
        );

        engine.music_stop();
        assert!(!engine.music_playing(), "stop clears playback");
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
