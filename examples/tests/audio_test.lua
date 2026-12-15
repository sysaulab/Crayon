-- version 1
-- Pure-Lua test generating synthetic WAV and MIDI files in memory,
-- then exercising the `music` and `sound` APIs.

local function u16_le(n)
  n = math.floor(n) % 0x10000
  return string.char(n % 256, math.floor(n / 256) % 256)
end

local function u32_le(n)
  n = math.floor(n) % 0x100000000
  local b0 = n % 256
  local b1 = math.floor(n / 256) % 256
  local b2 = math.floor(n / 65536) % 256
  local b3 = math.floor(n / 16777216) % 256
  return string.char(b0, b1, b2, b3)
end

local function u16_be(n)
  n = math.floor(n) % 0x10000
  return string.char(math.floor(n / 256) % 256, n % 256)
end

local function u32_be(n)
  n = math.floor(n) % 0x100000000
  local b0 = math.floor(n / 16777216) % 256
  local b1 = math.floor(n / 65536) % 256
  local b2 = math.floor(n / 256) % 256
  local b3 = n % 256
  return string.char(b0, b1, b2, b3)
end

local function make_wav_bytes(sample_rate, freq_hz, duration_sec)
  local count = math.max(1, math.floor(sample_rate * duration_sec))
  local pcm = {}
  local two_pi_f_over_sr = 2.0 * math.pi * freq_hz / sample_rate
  for i = 0, count - 1 do
    local env = 1.0 - (i / count)
    local sample = math.sin(two_pi_f_over_sr * i) * env * 0.6
    local byte = math.floor((sample + 1.0) * 127.5 + 0.5)
    if byte < 0 then byte = 0 elseif byte > 255 then byte = 255 end
    pcm[#pcm + 1] = string.char(byte)
  end
  local data = table.concat(pcm)
  local data_len = #data
  local fmt = u16_le(1)          -- PCM
    .. u16_le(1)                 -- mono
    .. u32_le(sample_rate)
    .. u32_le(sample_rate)       -- byte rate
    .. u16_le(1)                 -- block align
    .. u16_le(8)                 -- bits per sample

  return "RIFF"
    .. u32_le(36 + data_len)
    .. "WAVE"
    .. "fmt " .. u32_le(#fmt) .. fmt
    .. "data" .. u32_le(data_len) .. data
end

local function vlq(value)
  value = math.floor(value)
  if value < 0 then value = 0 end
  local bytes = { string.char(value % 128) }
  value = math.floor(value / 128)
  while value > 0 do
    bytes[#bytes + 1] = string.char((value % 128) + 128)
    value = math.floor(value / 128)
  end
  local rev = {}
  for i = #bytes, 1, -1 do
    rev[#rev + 1] = bytes[i]
  end
  return table.concat(rev)
end

local function make_midi_bytes()
  local tpq = 480
  local trk = {
    -- Tempo: 500,000 us/qn (120 BPM)
    vlq(0), "\xFF\x51\x03\x07\xA1\x20",
    -- Program change ch 0 -> 0 (Acoustic Grand Piano)
    vlq(0), "\xC0\x00",
    -- C4 (60), E4 (64), G4 (67) note on
    vlq(0), string.char(0x90, 60, 100),
    vlq(0), string.char(0x90, 64, 100),
    vlq(0), string.char(0x90, 67, 100),
    -- Note off after 1 quarter note
    vlq(tpq), string.char(0x80, 60, 0),
    vlq(0), string.char(0x80, 64, 0),
    vlq(0), string.char(0x80, 67, 0),
    -- End of track
    vlq(0), "\xFF\x2F\x00",
  }
  local track_data = table.concat(trk)
  local header = u16_be(0) .. u16_be(1) .. u16_be(tpq)
  return "MThd" .. u32_be(#header) .. header
    .. "MTrk" .. u32_be(#track_data) .. track_data
end

local function write_temp_file(ext, bytes)
  local path = os.tmpname() .. ext
  local f = assert(io.open(path, "wb"))
  f:write(bytes)
  f:close()
  return path
end

local wav_path = write_temp_file(".wav", make_wav_bytes(22050, 523.25, 0.2))
local mid_path = write_temp_file(".mid", make_midi_bytes())

local ok, err = pcall(function()
  -- Sound loading & one-shot playback
  local snd = sound.load(wav_path)
  assert(snd ~= nil, "sound.load should return a handle")
  sound.play(snd)
  sound.play(snd, { volume = 0.75, pitch = 1.15 })

  -- Controllable / pitched / looping voice
  local voice = sound.start(snd, { volume = 0.8, pitch = 1.0, loop = true })
  assert(voice ~= nil, "sound.start should return a voice handle")
  sound.pitch(voice, 1.25)
  sound.volume(voice, 0.5)
  sound.stop(voice)

  local voice2 = sound.start(snd, { volume = 0.6, pitch = 0.9, loop = false })
  assert(voice2 ~= nil)
  sound.stop()

  -- Music loading & transport
  music.load(mid_path)
  music.loop(false)
  music.volume(0.65)
  music.tempo(1.2)
  music.play()
  music.pause()
  music.play()
  music.stop()
  assert(music.playing() == false, "music.playing() should be false after stop")
end)

-- Always clean up temp files
os.remove(wav_path)
os.remove(mid_path)

if not ok then
  error("audio_test.lua failed: " .. tostring(err))
end

print("audio_test.lua passed!")
