-- version 1
-- text_demo.lua — Kinetic typography & variable-font showcase for Crayon

local W, H = canvas.w(), canvas.h()
flipon(60)
canvas.speed(0)

local frame = 0
local paused = false
local mode = 1 -- 1: Breathing Weight & Width, 2: Kinetic Wave & Spacing, 3: Terminal Typewriter & Color Priority
local mode_names = {
    "1: Weight & Width Morph",
    "2: Kinetic Wave & Tracking",
    "3: Terminal Cursor & Color Priority"
}

local function clamp(v, lo, hi)
    if v < lo then return lo end
    if v > hi then return hi end
    return v
end

local function lerp(a, b, t)
    return a + (b - a) * t
end

-- Draw a subtle frame border and top HUD using text.draw (does not disturb terminal cursor)
local function draw_hud(t)
    pen("#334155", 2)
    rectangle(12, 12, W - 24, H - 24)

    fullrectangle(12, 12, W - 24, 34)
    text.draw("CRAYON TEXT ENGINE", 24, 20, {
        size = 16,
        weight = 800,
        width = 85,
        color = "#f8fafc"
    })

    local status = string.format("[%s]  Tab/1-3: scene  Space: pause  Q: quit", mode_names[mode])
    local sw = text.measure(status, { size = 13, weight = 400, width = 80 })
    text.draw(status, W - 24 - sw, 22, {
        size = 13,
        weight = 400,
        width = 80,
        color = "#94a3b8"
    })

    -- Live telemetry strip at bottom
    local pulse = 0.5 + 0.5 * math.sin(t * 2.2)
    local live_w = math.floor(lerp(100, 900, pulse))
    local live_wdth = lerp(62.5, 100.0, 0.5 + 0.5 * math.cos(t * 1.7))
    local info = string.format("frame=%d  wght=%d  wdth=%.1f", frame, live_w, live_wdth)
    text.draw(info, 24, H - 34, {
        size = 13,
        weight = 500,
        color = "#64748b"
    })
end

-- Scene 1: Variable weight (100..900) & width (62.5..100) showcase
local function scene_weight_width(t)
    local title = "NOTO SANS MONO VARIABLE"
    local title_opts = {
        size = 34,
        weight = math.floor(lerp(200, 900, 0.5 + 0.5 * math.sin(t * 1.8))),
        width = lerp(65.0, 100.0, 0.5 + 0.5 * math.cos(t * 1.4)),
        letter_spacing = lerp(0, 6, 0.5 + 0.5 * math.sin(t * 1.1)),
        color = "#0f172a"
    }
    local tw = text.measure(title, title_opts)
    text.draw(title, (W - tw) * 0.5, 64, title_opts)

    -- Left column: 5 weight bands animating across the full wght range
    text.at(36, 128)
    local weights = { 100, 300, 500, 700, 900 }
    local accents = { "#64748b", "#0284c7", "#0d9488", "#d97706", "#dc2626" }
    for i, base_w in ipairs(weights) do
        local shift = math.sin(t * 2.5 + i * 0.8) * 140
        local w_val = clamp(base_w + shift, 100, 900)
        pen(accents[i], 3)
        fullcircle(44, 136 + (i - 1) * 34, 5)
        text.at(58, 128 + (i - 1) * 34)
        text.println(string.format("wght %03d -> %.0f", base_w, w_val), {
            size = 18,
            weight = w_val,
            width = 90,
            color = accents[i]
        })
    end

    -- Right column: width axis morphing + italic/underline styles
    local rx = W * 0.52
    local cond_width = lerp(62.5, 100.0, 0.5 + 0.5 * math.sin(t * 2.0))
    local exp_width = lerp(100.0, 62.5, 0.5 + 0.5 * math.sin(t * 2.0))

    text.draw("width 62.5..100", rx, 128, { size = 18, weight = 600, width = cond_width, color = "#7c3aed" })
    text.draw("width 100..62.5", rx, 162, { size = 18, weight = 600, width = exp_width, color = "#db2777" })
    text.draw("bold italic sweep", rx, 196, { size = 18, weight = 700, width = 85, italic = true, color = "#1d4ed8" })
    text.draw("underlined accent", rx, 230, { size = 18, weight = 500, underline = true, color = "#15803d" })

    -- Centered interactive callout reacting to mouse position
    local mx, my = mouse()
    local callout = string.format("pointer (%d, %d) — click canvas to cycle scene", math.floor(mx), math.floor(my))
    local cw = text.measure(callout, { size = 16, weight = 500 })
    text.draw(callout, (W - cw) * 0.5, H - 72, {
        size = 16,
        weight = 500,
        color = "#334155"
    })
end

-- Scene 2: Kinetic sine wave with per-character tracking & weight modulation
local function scene_kinetic_wave(t)
    local banner = "KINETIC TYPE"
    local base_y = H * 0.36
    local spacing_pulse = lerp(-2, 14, 0.5 + 0.5 * math.sin(t * 1.6))

    -- Measure total span with dynamic spacing for clean centering
    local total_w = 0
    for i = 1, #banner do
        local ch = banner:sub(i, i)
        local phase = t * 4.0 - i * 0.45
        local w_val = lerp(250, 900, 0.5 + 0.5 * math.sin(phase))
        local wd_val = lerp(70, 100, 0.5 + 0.5 * math.cos(phase))
        local gw = text.measure(ch, {
            size = 38,
            weight = w_val,
            width = wd_val,
            letter_spacing = spacing_pulse
        })
        total_w = total_w + gw
    end

    local cursor_x = (W - total_w) * 0.5
    local palette = { "#ef4444", "#f97316", "#eab308", "#22c55e", "#06b6d4", "#3b82f6", "#8b5cf6", "#ec4899" }

    for i = 1, #banner do
        local ch = banner:sub(i, i)
        local phase = t * 4.0 - i * 0.45
        local y_off = math.sin(phase) * 26
        local w_val = lerp(250, 900, 0.5 + 0.5 * math.sin(phase))
        local wd_val = lerp(70, 100, 0.5 + 0.5 * math.cos(phase))
        local col = palette[((i - 1) % #palette) + 1]

        local opts = {
            size = 38,
            weight = w_val,
            width = wd_val,
            italic = (i % 3 == 0),
            color = col
        }
        text.draw(ch, cursor_x, base_y + y_off, opts)
        local gw = text.measure(ch, opts)
        cursor_x = cursor_x + gw + spacing_pulse
    end

    local sub = string.format("letter_spacing = %.1f px", spacing_pulse)
    local sub_w = text.measure(sub, { size = 16, weight = 400 })
    text.draw(sub, (W - sub_w) * 0.5, H * 0.64, { size = 16, weight = 400, color = "#475569" })
end

-- Scene 3: Terminal cursor flow, color priority, and text.reset()
local function scene_terminal_flow(t)
    text.reset()
    text.at(32, 64)

    -- Persistent default attributes + color
    text.attributes({
        size = 18,
        weight = 500,
        width = 85,
        line_height = 1.35,
        color = "#0f172a"
    })
    text.println("1. Default text.attributes color (#0f172a)")

    -- Active pen fallback when attributes.color is cleared via text.reset()
    text.reset()
    text.at(32, 102)
    pen("#b91c1c", 2)
    drawtext("2. drawtext inherits active pen (#b91c1c)")

    -- Positional color overrides pen
    drawtext("3. drawtext positional color overrides pen", nil, "#0369a1")

    -- Style keyword string as 2nd arg + positional color as 3rd
    drawtext("4. style keyword 'bold italic' + color", "bold italic", "#7e22ce")

    -- Options table color has highest priority
    text.println("5. opts.color beats positional & pen", {
        weight = 700,
        underline = true,
        color = "#be123c"
    })

    -- Inline text.print advancing horizontally, then text.newline
    local blink = (math.floor(t * 3) % 2 == 0) and "_" or " "
    text.print("6. text.print inline -> ", { weight = 600, color = "#047857" })
    text.print("continued" .. blink, { weight = 300, italic = true, color = "#0f766e" })
    text.newline(1)

    local cx, cy = text.pos()
    drawtext(string.format("7. cursor after newline -> (%.0f, %.0f)", cx, cy), { width = 75 }, "#475569")
end

while true do
    if keydown("q") then
        break
    end
    if keydown("tab") or mouseclick("left") then
        mode = (mode % #mode_names) + 1
    end
    if keydown("1") then mode = 1 end
    if keydown("2") then mode = 2 end
    if keydown("3") then mode = 3 end
    if keydown("space") then paused = not paused end

    if not paused then
        frame = frame + 1
    end
    local t = frame / 60.0

    clear()
    pen("#fafaf9", 1)
    fullrectangle(0, 0, W, H)

    if mode == 1 then
        scene_weight_width(t)
    elseif mode == 2 then
        scene_kinetic_wave(t)
    else
        scene_terminal_flow(t)
    end

    draw_hud(t)
    flip()
end

flipoff()
