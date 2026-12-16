-- version 1
-- CRAYON-90: Wax Crayons on Paper Demoscene
-- Built around a crisp white paper canvas with layered crayon strokes,
-- stippled depth, 3D nested polyhedra, procedural chiptune audio,
-- and full keyboard, mouse, and gamepad controls.

local W, H = 640, 480
canvas.reset(W, H)
canvas.speed(0)
flipon(60)

local sin, cos, sqrt, floor, max, min = math.sin, math.cos, math.sqrt, math.floor, math.max, math.min

-- Rich, saturated crayon palette suited for white paper
local palette = {
    "#d92b3a", -- crimson crayon
    "#e86a17", -- tangerine crayon
    "#eab308", -- cadmium yellow crayon
    "#15803d", -- forest green crayon
    "#0284c7", -- cerulean blue crayon
    "#4f46e5", -- ultramarine crayon
    "#9333ea", -- royal violet crayon
    "#db2777", -- magenta crayon
}

local function pick_crayon(idx)
    local n = #palette
    local i = ((floor(idx) - 1) % n) + 1
    return palette[i]
end

-- Subtle paper tooth / fibers sprinkled lightly on the white page
local paper_specks = {}
for i = 1, 140 do
    paper_specks[i] = {
        x = math.random() * W,
        y = math.random() * H,
        r = 1 + math.random() * 1.4,
        col = (i % 3 == 0) and "#e2e8f0" or "#cbd5e1"
    }
end

-- 3D Geometry: Outer Icosahedron + Inner Octahedron
local phi = (1 + sqrt(5)) / 2
local ico_verts = {
    {-1,  phi, 0}, { 1,  phi, 0}, {-1, -phi, 0}, { 1, -phi, 0},
    { 0, -1,  phi}, { 0,  1,  phi}, { 0, -1, -phi}, { 0,  1, -phi},
    { phi, 0, -1}, { phi, 0,  1}, {-phi, 0, -1}, {-phi, 0,  1}
}
for i, v in ipairs(ico_verts) do
    local len = sqrt(v[1]^2 + v[2]^2 + v[3]^2)
    v[1], v[2], v[3] = v[1]/len, v[2]/len, v[3]/len
end

local ico_edges = {
    {1,2},{1,6},{1,8},{1,11},{1,12},
    {2,6},{2,8},{2,9},{2,10},
    {3,4},{3,5},{3,7},{3,11},{3,12},
    {4,5},{4,7},{4,9},{4,10},
    {5,6},{5,10},{5,12},
    {6,10},{6,12},
    {7,8},{7,9},{7,11},
    {8,9},{8,11},
    {9,10},{11,12}
}

local oct_verts = {
    { 1, 0, 0}, {-1, 0, 0},
    { 0, 1, 0}, { 0,-1, 0},
    { 0, 0, 1}, { 0, 0,-1}
}
local oct_edges = {
    {1,3},{1,4},{1,5},{1,6},
    {2,3},{2,4},{2,5},{2,6},
    {3,5},{3,6},{4,5},{4,6}
}

-- 3D Starfield / Confetti Bits
local bits = {}
for i = 1, 75 do
    bits[i] = {
        x = (math.random() - 0.5) * 420,
        y = (math.random() - 0.5) * 420,
        z = math.random() * 400 + 10,
        cidx = math.random(1, #palette)
    }
end

local trail = {}

-- Procedural Demoscene Chiptune Sequence (C minor pentatonic)
local scale = { 48, 51, 55, 58, 60, 63, 67, 70, 72, 75, 79 }
local bassline = { 36, 36, 43, 41, 39, 39, 34, 31 }
local step_idx = 0
local audio_enabled = true

local function midi_to_hz(m)
    return 440.0 * (2.0 ^ ((m - 69.0) / 12.0))
end

-- Simulation state
local t = 0.0
local rot_x, rot_y, rot_z = 0.4, 0.2, 0.0
local vel_x, vel_y = 0.018, 0.024
local morph_amount = 0.0
local wireframe_mode = false
local snap_flash = 0
local frame = 0

local function rotate_3d(x, y, z, ax, ay, az)
    local cy, sy = cos(ax), sin(ax)
    local y1 = y * cy - z * sy
    local z1 = y * sy + z * cy

    local cx, sx = cos(ay), sin(ay)
    local x2 = x * cx + z1 * sx
    local z2 = -x * sx + z1 * cx

    local cz, sz = cos(az), sin(az)
    local x3 = x2 * cz - y1 * sz
    local y3 = x2 * sz + y1 * cz
    return x3, y3, z2
end

-- Draw a hand-scrawled crayon line built from staggered blot() stamps
local function crayon_stroke(x1, y1, x2, y2, color, radius)
    local dx, dy = x2 - x1, y2 - y1
    local dist = sqrt(dx * dx + dy * dy)
    local steps = max(2, floor(dist / max(2.5, radius * 0.45)))
    pen(color, radius)
    for i = 0, steps do
        local u = i / steps
        local jitter = sin(u * 19.0 + x1 * 0.05 + y2 * 0.05) * (radius * 0.14)
        local px = x1 + dx * u + jitter
        local py = y1 + dy * u - jitter
        blot(px, py)
    end
end

while not key("q") do
    frame = frame + 1
    t = t + 0.016

    -- 1. INPUT HANDLING (Keyboard, Mouse, Gamepad)
    if keydown("m") or gpdown("select") then
        audio_enabled = not audio_enabled
    end
    if keydown("space") or gpdown("abutton") then
        wireframe_mode = not wireframe_mode
        if audio_enabled then playnote(880, 0.08) end
    end
    if keydown("p") or gpdown("ybutton") then
        snap_flash = 6
    end

    local steer_x, steer_y = 0, 0
    if key("left") or gp("left") then steer_y = steer_y - 0.04 end
    if key("right") or gp("right") then steer_y = steer_y + 0.04 end
    if key("up") or gp("up") then steer_x = steer_x - 0.04 end
    if key("down") or gp("down") then steer_x = steer_x + 0.04 end

    if gpconnected() then
        local lx, ly = gpaxis("leftx"), gpaxis("lefty")
        if math.abs(lx) > 0.15 then steer_y = steer_y + lx * 0.05 end
        if math.abs(ly) > 0.15 then steer_x = steer_x + ly * 0.05 end
    end

    vel_x = vel_x * 0.94 + steer_x * 0.15 + 0.0012
    vel_y = vel_y * 0.94 + steer_y * 0.15 + 0.0016
    rot_x = rot_x + vel_x
    rot_y = rot_y + vel_y
    rot_z = rot_z + 0.007

    local target_morph = 0.0
    if mousedown("left") or gp("bbutton") or gp("rt") then
        target_morph = 1.0
    end
    morph_amount = morph_amount + (target_morph - morph_amount) * 0.15

    -- 2. PROCEDURAL AUDIO SEQUENCER
    if audio_enabled and (frame % 9 == 0) then
        step_idx = step_idx + 1
        local bass_note = bassline[((floor(step_idx / 2) - 1) % #bassline) + 1]
        if step_idx % 2 == 1 then
            playnote(midi_to_hz(bass_note), 0.18)
        else
            local arp_idx = ((step_idx * 3 + floor(morph_amount * 4)) % #scale) + 1
            local note_hz = midi_to_hz(scale[arp_idx] + (morph_amount > 0.5 and 12 or 0))
            playnote(note_hz, 0.11)
        end
    end

    -- 3. WHITE PAPER BASE + SUBTLE TOOTH + CRAYON WASH RIBBONS
    clear()

    for i = 1, #paper_specks do
        local sp = paper_specks[i]
        dot(sp.x, sp.y, sp.col)
    end

    -- Broad translucent crayon ribbons layered over white paper
    local bands = 3
    for b = 1, bands do
        local col = pick_crayon(t * 1.4 + b * 2)
        pen(col, 22)
        for x = 0, W, 22 do
            local wave = sin(x * 0.012 + t * 1.8 + b * 2.1) * 42
                       + cos(x * 0.025 - t * 1.1) * 18
            local y = H * 0.5 + wave + (b - 2) * 58
            blot(x, y)
        end
    end

    -- 4. 3D CRAYON STIPPLE / CONFETTI FIELD
    local speed = 3.5 + morph_amount * 9.0
    for i = 1, #bits do
        local s = bits[i]
        s.z = s.z - speed
        if s.z <= 2 then
            s.x = (math.random() - 0.5) * 420
            s.y = (math.random() - 0.5) * 420
            s.z = 400
            s.cidx = math.random(1, #palette)
        end
        local k = 220.0 / s.z
        local sx = W * 0.5 + s.x * k
        local sy = H * 0.5 + s.y * k
        if sx >= 0 and sx < W and sy >= 0 and sy < H then
            local r = max(2, floor((1.0 - s.z / 400) * 6))
            pen(pick_crayon(s.cidx), r)
            dot(sx, sy)
        end
    end

    -- 5. INNER OCTAHEDRON (Wax-crayon core)
    local proj_oct = {}
    local core_scale = 68 + sin(t * 5.0) * 10 + morph_amount * 35
    for i, v in ipairs(oct_verts) do
        local rx, ry, rz = rotate_3d(v[1], v[2], v[3], -rot_x * 1.6, -rot_y * 1.4, rot_z * 2.0)
        local fov = 320 / (rz + 3.4)
        proj_oct[i] = {
            x = W * 0.5 + rx * core_scale * fov / 95,
            y = H * 0.5 + ry * core_scale * fov / 95,
            z = rz
        }
    end

    for idx, e in ipairs(oct_edges) do
        local p1, p2 = proj_oct[e[1]], proj_oct[e[2]]
        crayon_stroke(p1.x, p1.y, p2.x, p2.y, pick_crayon(t * 2.0 + idx), 4)
    end

    -- 6. OUTER MORPHING ICOSAHEDRON
    local proj_ico = {}
    local base_scale = 145 + sin(t * 2.5) * 8
    for i, v in ipairs(ico_verts) do
        local spike = 1.0 + morph_amount * 0.42 * sin(t * 8.0 + i * 1.7)
        local rx, ry, rz = rotate_3d(v[1] * spike, v[2] * spike, v[3] * spike, rot_x, rot_y, rot_z)
        local fov = 320 / (rz + 3.6)
        proj_ico[i] = {
            x = W * 0.5 + rx * base_scale * fov / 95,
            y = H * 0.5 + ry * base_scale * fov / 95,
            z = rz
        }
    end

    local sorted_edges = {}
    for idx, e in ipairs(ico_edges) do
        local z_avg = (proj_ico[e[1]].z + proj_ico[e[2]].z) * 0.5
        sorted_edges[idx] = { a = e[1], b = e[2], z = z_avg, idx = idx }
    end
    table.sort(sorted_edges, function(u, v) return u.z > v.z end)

    for _, e in ipairs(sorted_edges) do
        local p1, p2 = proj_ico[e.a], proj_ico[e.b]
        local depth_norm = max(0.0, min(1.0, (1.2 - e.z) / 2.4))
        local col = pick_crayon(e.idx + t * 1.5 + morph_amount * 3)
        local thick = wireframe_mode and 3 or max(3, floor(3 + depth_norm * 7))
        crayon_stroke(p1.x, p1.y, p2.x, p2.y, col, thick)
    end

    -- Crayoned node dots
    for i, p in ipairs(proj_ico) do
        local depth_norm = max(0.0, min(1.0, (1.2 - p.z) / 2.4))
        local r = 3 + depth_norm * 4
        fullcircle(p.x, p.y, r, pick_crayon(i + floor(t)))
    end

    -- 7. TOP & BOTTOM CRAYON BORDER BANDS ON WHITE PAPER
    for x = 0, W - 10, 10 do
        local bar_h = 8 + sin(x * 0.03 + t * 4.0) * 5
        local col = pick_crayon((x / 45) + t * 2.0)
        pen(col, max(3, floor(bar_h * 0.6)))
        blot(x + 4, 6 + bar_h * 0.3)
        blot(x + 4, H - 6 - bar_h * 0.3)
    end

    -- 8. INTERACTIVE CRAYON SCRIBBLE TRAIL
    local mx, my = mouse()
    if mx and my and mx > 0 and my > 0 then
        table.insert(trail, { x = mx, y = my, life = 1.0, cidx = floor(t * 4) + 1 })
    end
    for i = #trail, 1, -1 do
        local pt = trail[i]
        pt.life = pt.life - 0.035
        if pt.life <= 0 then
            table.remove(trail, i)
        else
            pen(pick_crayon(pt.cidx), max(2, floor(pt.life * 12)))
            blot(pt.x, pt.y)
        end
    end

    -- 9. SCREENSHOT CAPTURE
    if snap_flash > 0 then
        if snap_flash == 6 then
            savepng("crayon_paper_demo.png")
            if audio_enabled then playnote(1046.5, 0.12) end
        end
        snap_flash = snap_flash - 1
    end

    flip()
end

flipoff()