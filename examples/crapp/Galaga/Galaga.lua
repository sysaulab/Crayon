-- version 2
-- CRAYON GALAGA -- procedural arcade shooter for Crayon.
-- Single-file, self-contained.
--
-- Controls
--   Move   : Left/Right arrows, A/D, or gamepad left stick
--   Fire   : Space or gamepad A button
--   Pause  : P or gamepad Start
--   Menu   : Game > New Game / Pause / Reset High Score
--
-- Everything is drawn with fullpolygon/fullcircle; no assets, no audio.

local W, H = 1280, 800
local DT = 1 / 60

canvas.reset(W, H)
flipon(60)

local unpack = table.unpack or unpack
math.randomseed(os.time() + math.floor((os.clock() or 0) * 1000))

-- ------------------------------------------------------------------
-- palette
-- ------------------------------------------------------------------
local C_BG      = "#04050d"
local C_STAR1   = "#2c3860"
local C_STAR2   = "#5f74b8"
local C_STAR3   = "#c9d8ff"
local C_PLAYER  = "#39e6ff"
local C_PLAYER2 = "#d9feff"
local C_BULLET  = "#ffe066"
local C_BULLET2 = "#ffffff"
local C_EBULLET = "#ff8c42"
local C_SCOUT   = "#ff5d5d"
local C_SCOUT2  = "#ffc9c9"
local C_HEAVY   = "#c86bff"
local C_HEAVY2  = "#ecd2ff"
local C_HUD     = "#a8c8ff"
local C_HUD_DIM = "#6f86b8"

-- ------------------------------------------------------------------
-- helpers
-- ------------------------------------------------------------------
local function clamp(v, lo, hi)
  if v < lo then return lo elseif v > hi then return hi else return v end
end

local function rand(a, b)
  return a + math.random() * (b - a)
end

local function randi(a, b)
  return math.floor(rand(a, b + 1))
end

local function bez(p0x, p0y, p1x, p1y, p2x, p2y, t)
  local u = 1 - t
  return u * u * p0x + 2 * u * t * p1x + t * t * p2x,
         u * u * p0y + 2 * u * t * p1y + t * t * p2y
end

local function drawPoly(pts, color)
  local n = #pts
  local args = {}
  for i = 1, n do args[i] = pts[i] end
  args[n + 1] = color
  fullpolygon(unpack(args, 1, n + 1))
end

local function scalePts(pts, cx, cy, s)
  local out = {}
  for i = 1, #pts, 2 do
    out[i]     = cx + (pts[i]     - cx) * s
    out[i + 1] = cy + (pts[i + 1] - cy) * s
  end
  return out
end

local function drawCentered(s, y, opts)
  local w, h = text.measure(s, opts)
  text.draw(s, (W - w) / 2, y, opts)
end

-- ------------------------------------------------------------------
-- persistent high score
-- ------------------------------------------------------------------
local highscore = setting("highscore") or 0
if type(highscore) ~= "number" then highscore = 0 end

-- ------------------------------------------------------------------
-- starfield (3 parallax layers)
-- ------------------------------------------------------------------
local stars = {}
do
  local defs = {
    { n = 46, speed = 24,  r = 0.9, c = C_STAR1 },
    { n = 28, speed = 64,  r = 1.4, c = C_STAR2 },
    { n = 16, speed = 128, r = 2.1, c = C_STAR3 },
  }
  for _, d in ipairs(defs) do
    for _ = 1, d.n do
      stars[#stars + 1] = {
        x = rand(0, W),
        y = rand(0, H),
        speed = d.speed * rand(0.8, 1.25),
        r = d.r * rand(0.85, 1.15),
        c = d.c,
      }
    end
  end
end

local function updateStars(dt)
  for _, s in ipairs(stars) do
    s.y = s.y + s.speed * dt
    if s.y > H + 4 then
      s.y = -4
      s.x = rand(0, W)
    end
  end
end

local function drawStars()
  for _, s in ipairs(stars) do
    fullcircle(s.x, s.y, s.r, s.c)
  end
end

-- ------------------------------------------------------------------
-- formation layout (8 x 5, center-out, bottom rows first)
-- ------------------------------------------------------------------
local COLS, ROWS = 8, 5

local function slotPos(c, r)
  local x = 640 + (c - (COLS + 1) / 2) * 112
  local y = 120 + (r - 1) * 64
  return x, y
end

local SLOT_ORDER = {}
do
  local cols = {}
  local half = COLS / 2
  for i = 1, half do
    cols[#cols + 1] = half - i + 1
    cols[#cols + 1] = half + i
  end
  for r = ROWS, 1, -1 do
    for _, c in ipairs(cols) do
      SLOT_ORDER[#SLOT_ORDER + 1] = { c = c, r = r }
    end
  end
end

-- ------------------------------------------------------------------
-- game state
-- ------------------------------------------------------------------
local player = {
  x = 640, y = 700, r = 16, speed = 660,
  cooldown = 0, invuln = 0, alive = true,
}

local pbullets = {}
local ebullets = {}
local enemies = {}
local particles = {}

local wave = 0
local score = 0
local lives = 3
local state = "title"      -- "title" | "play" | "over"
local paused = false
local stateTimer = 0
local waveBanner = 0
local waveBannerText = ""
local formFireTimer = 0
local diveTimer = 0
local nextWaveTimer = nil
local wasNewHigh = false
local time = 0

-- ------------------------------------------------------------------
-- particles
-- ------------------------------------------------------------------
local function spawnParticles(x, y, n, color, spread)
  local sp0 = spread or 1
  for _ = 1, n do
    local a = rand(0, math.pi * 2)
    local sp = rand(40, 260) * sp0
    local ttl = rand(0.25, 0.6)
    particles[#particles + 1] = {
      x = x, y = y,
      vx = math.cos(a) * sp,
      vy = math.sin(a) * sp,
      ttl = ttl, maxlife = ttl,
      r = rand(1.5, 4.5),
      c = color or "#ffb347",
    }
  end
end

local function updateParticles(dt)
  for i = #particles, 1, -1 do
    local p = particles[i]
    p.x = p.x + p.vx * dt
    p.y = p.y + p.vy * dt
    local damp = 1 - 1.8 * dt
    if damp < 0 then damp = 0 end
    p.vx = p.vx * damp
    p.vy = p.vy * damp
    p.ttl = p.ttl - dt
    if p.ttl <= 0 then table.remove(particles, i) end
  end
end

-- ------------------------------------------------------------------
-- enemy motion
-- ------------------------------------------------------------------
local function startEnter(e)
  if math.random() < 0.5 then
    e.p0x, e.p0y = -80, rand(120, 540)
    e.p1x, e.p1y = rand(180, 520), rand(40, 720)
  else
    e.p0x, e.p0y = W + 80, rand(120, 540)
    e.p1x, e.p1y = W - rand(180, 520), rand(40, 720)
  end
  e.p2x, e.p2y = e.sx, e.sy
  e.t = 0
  e.dur = rand(1.6, 2.4)
  e.x, e.y = e.p0x, e.p0y
  e.state = "enter"
end

local function startDive(e)
  e.p0x, e.p0y = e.x, e.y
  local tx = clamp(player.x + rand(-220, 220), 50, W - 50)
  e.p2x, e.p2y = tx, H + 90
  e.p1x = clamp(e.sx + rand(-420, 420), 40, W - 40)
  e.p1y = rand(e.sy + 90, 640)
  e.t = 0
  e.dur = rand(2.4, 3.4) / (1 + wave * 0.04)
  e.shots = randi(1, 2 + math.min(3, wave))
  e.shotTimer = rand(0.25, 0.65)
  e.state = "dive"
end

local function startReturn(e)
  local ex = e.p2x
  e.p0x, e.p0y = ex, -80
  e.p1x, e.p1y = clamp(ex + rand(-280, 280), 40, W - 40), rand(60, 340)
  e.p2x, e.p2y = e.sx, e.sy
  e.t = 0
  e.dur = rand(1.4, 2.0)
  e.x, e.y = e.p0x, e.p0y
  e.state = "return"
end

-- Enemy shots always travel downward, leaning at most ~30 degrees off
-- vertical, so nothing ever streaks sideways across the bottom of the
-- screen. Aiming still tracks the player, but inside that cone.
local SHOT_MAX_LEAN = 0.58   -- ~tan(30 deg)

local function fireEnemyBullet(x, y, tx, ty, speed)
  if y > H - 8 then return end          -- never fire from off the bottom
  local dx = tx - x
  local dy = ty - y
  if dy < 140 then dy = 140 end         -- guarantee a downward component
  local maxdx = dy * SHOT_MAX_LEAN
  if dx > maxdx then dx = maxdx
  elseif dx < -maxdx then dx = -maxdx end
  local d = math.sqrt(dx * dx + dy * dy)
  if d < 1 then d = 1 end
  ebullets[#ebullets + 1] = {
    x = x, y = y, r = 6,
    vx = dx / d * speed,
    vy = dy / d * speed,
    life = 6,
  }
end

local function updateEnemy(e, dt)
  if e.state == "wait" then
    e.delay = e.delay - dt
    if e.delay <= 0 then startEnter(e) end
  elseif e.state == "enter" or e.state == "return" then
    e.t = e.t + dt / e.dur
    if e.t >= 1 then
      e.x, e.y = e.sx, e.sy
      e.state = "formation"
    else
      e.x, e.y = bez(e.p0x, e.p0y, e.p1x, e.p1y, e.p2x, e.p2y, e.t)
    end
  elseif e.state == "formation" then
    e.x = e.sx + math.sin(time * 1.6 + e.phase) * 5
    e.y = e.sy + math.cos(time * 1.3 + e.phase) * 5
  elseif e.state == "dive" then
    e.t = e.t + dt / e.dur
    if e.t >= 1 then
      startReturn(e)
    else
      e.x, e.y = bez(e.p0x, e.p0y, e.p1x, e.p1y, e.p2x, e.p2y, e.t)
            e.shotTimer = e.shotTimer - dt
      -- Only fire while still clearly above the player; once a diver
      -- passes the player's row it just flies off the bottom.
      if e.shotTimer <= 0 and e.shots > 0 and #ebullets < 28
          and e.y < player.y - 70 then
        e.shots = e.shots - 1
        e.shotTimer = rand(0.35, 0.7)
        fireEnemyBullet(e.x, e.y + e.r, player.x, player.y,
                        240 + math.min(150, wave * 12))
      end
    end
  end
end

-- ------------------------------------------------------------------
-- waves / start
-- ------------------------------------------------------------------
local function startWave(n)
  wave = n
  enemies = {}
  pbullets = {}
  ebullets = {}
  local count = math.min(#SLOT_ORDER, 12 + (n - 1) * 3)
  local heavyChance = clamp(0.12 + (n - 1) * 0.03, 0, 0.40)
  local delay = 0
  for i = 1, count do
    local slot = SLOT_ORDER[i]
    local sx, sy = slotPos(slot.c, slot.r)
    local heavy = math.random() < heavyChance
    enemies[#enemies + 1] = {
      kind = heavy and "heavy" or "scout",
      r = heavy and 18 or 14,
      hp = heavy and 2 or 1,
      points = heavy and 250 or 100,
      sx = sx, sy = sy,
      x = sx, y = sy,
      state = "wait",
      delay = delay,
      t = 0, dur = 1,
      phase = rand(0, math.pi * 2),
      shots = 0, shotTimer = 0,
      alive = true,
    }
    delay = delay + rand(0.07, 0.15)
  end
  formFireTimer = 1.4
  diveTimer = 2.0
  waveBanner = 1.8
  waveBannerText = "WAVE " .. n
end

local function resetPlayer()
  player.x = 640
  player.y = 700
  player.cooldown = 0
  player.invuln = 2.0
  player.alive = true
end

local function startGame()
  score = 0
  lives = 3
  particles = {}
  pbullets = {}
  ebullets = {}
  wasNewHigh = false
  nextWaveTimer = nil
  paused = false
  state = "play"
  stateTimer = 0
  resetPlayer()
  startWave(1)
end

-- ------------------------------------------------------------------
-- player
-- ------------------------------------------------------------------
local function playerFire()
  if player.cooldown > 0 then return end
  if #pbullets >= 2 then return end
  player.cooldown = 0.26
  pbullets[#pbullets + 1] = {
    x = player.x, y = player.y - 26, r = 5, vy = -980,
  }
end

local function updatePlayer(dt)
  local move = 0
  if key("left") or key("a") then move = move - 1 end
  if key("right") or key("d") then move = move + 1 end
  local ax = gpaxis("leftx")
  if math.abs(ax) > 0.18 then move = move + ax end
  move = clamp(move, -1, 1)
  player.x = clamp(player.x + move * player.speed * dt, 44, W - 44)
  if player.cooldown > 0 then player.cooldown = player.cooldown - dt end
  if player.invuln > 0 then player.invuln = player.invuln - dt end
  if key("space") or gp("abutton") then playerFire() end
end

-- ------------------------------------------------------------------
-- enemy fire + dive scheduling
-- ------------------------------------------------------------------
local function updateEnemyFire(dt)
  formFireTimer = formFireTimer - dt
  if formFireTimer <= 0 and #ebullets < 28 then
    local candidates = {}
    for _, e in ipairs(enemies) do
      if e.state == "formation" then candidates[#candidates + 1] = e end
    end
    if #candidates > 0 then
      local e = candidates[randi(1, #candidates)]
      fireEnemyBullet(e.x, e.y + e.r, player.x, player.y,
                      230 + math.min(160, wave * 12))
    end
    formFireTimer = math.max(0.4, 1.3 - wave * 0.06) * rand(0.7, 1.3)
  end

  diveTimer = diveTimer - dt
  if diveTimer <= 0 then
    local divers = 0
    local candidates = {}
    for _, e in ipairs(enemies) do
      if e.state == "formation" then
        candidates[#candidates + 1] = e
      elseif e.state == "dive" then
        divers = divers + 1
      end
    end
    if divers < 3 and #candidates > 0 then
      startDive(candidates[randi(1, #candidates)])
    end
    diveTimer = math.max(0.45, 1.5 - wave * 0.08) * rand(0.7, 1.4)
  end
end

-- ------------------------------------------------------------------
-- collisions
-- ------------------------------------------------------------------
local function hitPlayer()
  if player.invuln > 0 then return end
  lives = lives - 1
  spawnParticles(player.x, player.y, 24, "#ffd166", 1.4)
  spawnParticles(player.x, player.y, 10, C_PLAYER, 1.0)
  if lives <= 0 then
    player.alive = false
    state = "over"
    stateTimer = 0
    wasNewHigh = score > highscore
    if wasNewHigh then
      highscore = score
      setting("highscore", highscore)
    end
  else
    player.x = 640
    player.invuln = 2.2
    ebullets = {}
  end
end

local function updateCollisions()
  -- player bullets vs enemies
  for i = #pbullets, 1, -1 do
    local b = pbullets[i]
    local hit = false
    for _, e in ipairs(enemies) do
      if e.alive and e.state ~= "wait" then
        local dx, dy = e.x - b.x, e.y - b.y
        local rr = e.r + b.r
        if dx * dx + dy * dy < rr * rr then
          hit = true
          e.hp = e.hp - 1
          if e.hp <= 0 then
            e.alive = false
            score = score + e.points
            spawnParticles(e.x, e.y, 16,
              e.kind == "heavy" and C_HEAVY or C_SCOUT, 1.1)
            spawnParticles(e.x, e.y, 6, "#ffffff", 0.8)
          else
            spawnParticles(e.x, e.y, 6, "#ffffff", 0.7)
          end
          break
        end
      end
    end
    if hit then table.remove(pbullets, i) end
  end

  -- enemy bullets vs player
  if player.invuln <= 0 and player.alive then
    for i = #ebullets, 1, -1 do
      local b = ebullets[i]
      local dx, dy = player.x - b.x, player.y - b.y
      local rr = player.r + b.r
      if dx * dx + dy * dy < rr * rr then
        table.remove(ebullets, i)
        hitPlayer()
        break
      end
    end
  end

  -- diving enemies vs player
  if player.invuln <= 0 and player.alive then
    for _, e in ipairs(enemies) do
      if e.alive and e.state == "dive" then
        local dx, dy = player.x - e.x, player.y - e.y
        local rr = player.r + e.r
        if dx * dx + dy * dy < rr * rr then
          e.hp = 0
          e.alive = false
          spawnParticles(e.x, e.y, 14, C_SCOUT, 1.2)
          hitPlayer()
          break
        end
      end
    end
  end

  for i = #enemies, 1, -1 do
    if not enemies[i].alive then table.remove(enemies, i) end
  end
end

local function updateBullets(dt)
  for i = #pbullets, 1, -1 do
    local b = pbullets[i]
    b.y = b.y + b.vy * dt
    if b.y < -24 then table.remove(pbullets, i) end
  end
  for i = #ebullets, 1, -1 do
    local b = ebullets[i]
    b.x = b.x + b.vx * dt
    b.y = b.y + b.vy * dt
    b.life = b.life - dt
    if b.life <= 0 or b.y > H + 24
        or b.x < -24 or b.x > W + 24 then
      table.remove(ebullets, i)
    end
  end
end

-- ------------------------------------------------------------------
-- play update
-- ------------------------------------------------------------------
local function updatePlay(dt)
  updatePlayer(dt)
  updateEnemyFire(dt)
  for _, e in ipairs(enemies) do updateEnemy(e, dt) end
  updateBullets(dt)
  updateCollisions()
  updateParticles(dt)
  updateStars(dt)

  if waveBanner > 0 then waveBanner = waveBanner - dt end

  if #enemies == 0 and state == "play" then
    if not nextWaveTimer then nextWaveTimer = 1.1 end
    nextWaveTimer = nextWaveTimer - dt
    if nextWaveTimer <= 0 then
      nextWaveTimer = nil
      score = score + 500 * wave
      startWave(wave + 1)
    end
  end
end

-- ------------------------------------------------------------------
-- drawing
-- ------------------------------------------------------------------
local function drawPlayer()
  if not player.alive then return end
  local x, y = player.x, player.y
  local col, col2 = C_PLAYER, C_PLAYER2
  if player.invuln > 0 and math.floor(player.invuln * 14) % 2 == 0 then
    col, col2 = "#1b5c6b", "#4f8792"
  end
  local pts = {
    x, y - 24,
    x + 10, y - 4,
    x + 26, y + 16,
    x + 10, y + 10,
    x, y + 18,
    x - 10, y + 10,
    x - 26, y + 16,
    x - 10, y - 4,
  }
  drawPoly(pts, col)
  drawPoly(scalePts(pts, x, y, 0.52), col2)
  fullcircle(x, y - 6, 4, "#ffffff")
  fullcircle(x, y + 18, 5, "#ff9d3c")
end

local function drawEnemy(e)
  if e.state == "wait" then return end
  local x, y = e.x, e.y
  if e.kind == "scout" then
    drawPoly({
      x, y - 14,
      x + 14, y - 4,
      x + 18, y + 4,
      x + 10, y + 12,
      x, y + 16,
      x - 10, y + 12,
      x - 18, y + 4,
      x - 14, y - 4,
    }, C_SCOUT)
    fullcircle(x - 5, y - 2, 2.2, "#2a0b0b")
    fullcircle(x + 5, y - 2, 2.2, "#2a0b0b")
  else
    drawPoly({
      x, y - 18,
      x + 16, y - 8,
      x + 22, y + 2,
      x + 16, y + 14,
      x, y + 18,
      x - 16, y + 14,
      x - 22, y + 2,
      x - 16, y - 8,
    }, C_HEAVY)
    fullcircle(x - 6, y - 3, 2.6, "#1a0a26")
    fullcircle(x + 6, y - 3, 2.6, "#1a0a26")
    if e.hp > 1 then fullcircle(x, y, 3, "#ffffff") end
  end
end

local function drawBullets()
  for _, b in ipairs(pbullets) do
    fullcircle(b.x, b.y, b.r + 3, "#5c4408")
    fullcircle(b.x, b.y, b.r, C_BULLET)
    fullcircle(b.x, b.y - 2, b.r - 2.5, C_BULLET2)
  end
  for _, b in ipairs(ebullets) do
    fullcircle(b.x, b.y, b.r + 3, "#5a2a10")
    fullcircle(b.x, b.y, b.r, C_EBULLET)
    fullcircle(b.x, b.y, b.r - 2.6, "#ffe6cc")
  end
end

local function drawParticles()
  for _, p in ipairs(particles) do
    local k = p.ttl / p.maxlife
    fullcircle(p.x, p.y, p.r * k + 0.6, p.c)
  end
end

local function drawHUD()
  text.draw("SCORE  " .. score, 26, 16, { size = 24, color = C_HUD })
  text.draw("HIGH  " .. highscore, 26, 44, { size = 16, color = C_HUD_DIM })
  local s = "WAVE  " .. wave
  local w = text.measure(s, { size = 24 })
  text.draw(s, W - 26 - w, 16, { size = 24, color = C_HUD })
  for i = 1, lives do
    local lx = W - 34 - (i - 1) * 34
    local ly = 58
    fullpolygon(lx, ly - 8, lx + 8, ly + 6, lx - 8, ly + 6, C_PLAYER)
  end
end

local function drawWaveBanner()
  if waveBanner <= 0 then return end
  drawCentered(waveBannerText, 300,
    { size = 56, weight = 800, color = "#7fe8ff" })
end

local function drawTitle()
  drawCentered("CRAYON GALAGA", 170,
    { size = 78, weight = 800, color = "#7fe8ff" })
  drawCentered("procedural arcade shooter", 268,
    { size = 24, color = "#8aa4d8" })
  drawCentered("MOVE   ARROWS / A D / LEFT STICK", 420,
    { size = 22, color = C_HUD })
  drawCentered("FIRE   SPACE / A BUTTON", 456,
    { size = 22, color = C_HUD })
  drawCentered("PAUSE  P / START", 492,
    { size = 22, color = C_HUD })
  local pulse = 0.5 + 0.5 * math.sin(time * 4)
  local col = pulse > 0.5 and "#ffe066" or "#c9a83a"
  drawCentered("PRESS SPACE OR A TO START", 596,
    { size = 30, color = col })
  drawCentered("HIGH SCORE  " .. highscore, 664,
    { size = 22, color = "#ffb347" })
end

local function drawOver()
  drawCentered("GAME OVER", 220,
    { size = 68, weight = 800, color = "#ff6b6b" })
  drawCentered("SCORE  " .. score, 330,
    { size = 34, color = "#ffffff" })
  drawCentered("WAVE  " .. wave, 380,
    { size = 26, color = C_HUD })
  if wasNewHigh then
    drawCentered("NEW HIGH SCORE!", 436,
      { size = 26, color = "#ffe066" })
  else
    drawCentered("HIGH  " .. highscore, 436,
      { size = 26, color = "#ffb347" })
  end
  if stateTimer > 0.8 then
    local pulse = 0.5 + 0.5 * math.sin(time * 4)
    local col = pulse > 0.5 and "#ffe066" or "#c9a83a"
    drawCentered("PRESS SPACE OR A TO PLAY AGAIN", 596,
      { size = 28, color = col })
  end
end

local function drawPause()
  drawCentered("PAUSED", 340,
    { size = 68, weight = 800, color = "#ffffff" })
  drawCentered("PRESS P OR START TO RESUME", 430,
    { size = 24, color = C_HUD })
end

-- ------------------------------------------------------------------
-- menu (Lua-only API)
-- ------------------------------------------------------------------
if menu and menu.add then
  local gameMenu = menu.add("Game")
  menu.item(gameMenu, "New Game", {
    on_click = function() startGame() end,
    accelerator = "CmdOrCtrl+N",
  })
  menu.item(gameMenu, "Pause / Resume", {
    on_click = function()
      if state == "play" then paused = not paused end
    end,
    accelerator = "CmdOrCtrl+P",
  })
  menu.separator(gameMenu)
  menu.item(gameMenu, "Reset High Score", {
    on_click = function()
      highscore = 0
      setting("highscore", 0)
    end,
  })
end

-- ------------------------------------------------------------------
-- main loop
-- ------------------------------------------------------------------
while true do
  local dt = DT
  time = time + dt

  local startPressed = keydown("space") or keydown("enter")
    or gpdown("abutton") or gpdown("start")
  local pausePressed = keydown("p") or gpdown("start")

  if state == "title" then
    updateStars(dt)
    updateParticles(dt)
    if startPressed then startGame() end
  elseif state == "play" then
    if pausePressed then paused = not paused end
    if not paused then
      updatePlay(dt)
    else
      updateStars(dt)
    end
    stateTimer = stateTimer + dt
  elseif state == "over" then
    stateTimer = stateTimer + dt
    updateStars(dt)
    updateParticles(dt)
    if stateTimer > 0.8 and (keydown("space") or keydown("enter")
        or gpdown("abutton") or gpdown("start")) then
      startGame()
    end
  end

  clear(C_BG)
  drawStars()

  if state == "title" then
    drawTitle()
  else
    for _, e in ipairs(enemies) do drawEnemy(e) end
    drawPlayer()
    drawBullets()
    drawParticles()
    drawHUD()
    if waveBanner > 0 and state == "play" then drawWaveBanner() end
    if paused and state == "play" then drawPause() end
    if state == "over" then drawOver() end
  end

  flip()
end