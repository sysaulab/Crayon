-- version 1
-- music.lua — list .mid / .midi files beside this script and play them.
--
-- Crayon prefixes package.path with "<scriptdir>/?.lua", which is how a .lua
-- script finds its own folder here (Lua's debug library is not loaded).

-- 1. Find the script's folder from the first package.path entry.
local function script_dir()
  local first = (package.path or ""):match("^(.-);") or ""
  return first:match("^(.*)/%?%.lua$") or "."
end

-- 2. List .mid/.midi files in that folder. `ls` is not available on Windows,
--    so pick the platform's directory command.
local function list_midis(dir)
  local out = {}
  if type(io.popen) ~= "function" then
    return out, "io.popen is not available; cannot list files."
  end
  local cmd
  if package.config:sub(1, 1) == "\\" then
    cmd = string.format('dir /b "%s" 2>nul', dir)
  else
    cmd = string.format('ls -1 "%s" 2>/dev/null', dir)
  end
  local pipe = io.popen(cmd)
  if not pipe then
    return out, "Could not list " .. dir
  end
  for name in pipe:lines() do
    local l = name:lower()
    if l:match("%.mid$") or l:match("%.midi$") then
      out[#out + 1] = name
    end
  end
  pipe:close()
  table.sort(out, function(a, b) return a:lower() < b:lower() end)
  return out, nil
end

local dir = script_dir()
local files, list_error = list_midis(dir)
local sel   = 1     -- highlighted row
local cur   = nil   -- currently loaded file
local msg   = ""

canvas.reset(720, 560)
text.reset()
flipon(30)

while true do
  -- ── input ──────────────────────────────────────────────
  if keydown("up")   and sel > 1        then sel = sel - 1 end
  if keydown("down") and sel < #files   then sel = sel + 1 end

  if (keydown("enter") or keydown("space")) and #files > 0 then
    if cur == files[sel] and music.playing() then
      music.stop(); cur = nil; msg = ""
    else
      music.stop()
      local ok, err = pcall(music.load, files[sel])   -- resolves beside script
      if ok then
        music.loop(true)
        music.volume(0.7)
        music.play()
        cur = files[sel]
        msg = "Playing: " .. files[sel]
      else
        msg = "Error: " .. tostring(err)
      end
    end
  end

  if keydown("s") then music.stop(); cur = nil; msg = "" end

  -- ── draw ───────────────────────────────────────────────
  clear()

  pen("black")
  text.at(24, 20)
  text.attributes({ weight = 700, size = 22 })
  text.println("MIDI Player")

  pen("gray40")
  text.attributes({ weight = 400, size = 12 })
  text.at(24, 52)
  text.println(dir)

  text.at(24, 100)
  if #files == 0 then
    pen("gray30")
    text.attributes({ weight = 400, size = 16 })
    text.println("No .mid / .midi files found here.")
    text.newline()
    text.println("Put MIDI files next to this script and re-run.")
  else
    text.attributes({ weight = 400, size = 15 })
    for i, name in ipairs(files) do
      local playing = (cur == name and music.playing())
      if i == sel then
        pen("blue")
      elseif playing then
        pen("darkgreen")
      else
        pen("black")
      end
      text.print(i == sel and "> " or "  ")
      text.print(playing and "* " or "  ")
      text.println(name)
    end
  end

  if list_error then
    text.at(24, 480)
    pen("firebrick")
    text.attributes({ weight = 400, size = 12 })
    text.println(list_error)
  end

  text.at(24, 510)
  pen("gray50")
  text.attributes({ weight = 400, size = 12 })
  text.println("Up/Down: select    Enter/Space: play/stop    S: stop")

  if msg ~= "" then
    text.at(24, 532)
    pen("darkgreen")
    text.println(msg)
  end

  flip()
end
