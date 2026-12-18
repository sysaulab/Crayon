-- Emoji.lua -- a small color-emoji showcase
--
-- Click or press Space to release another emoji. Left/Right (or 1-6) switch
-- themes, R resets, and Q quits. Emoji use their own palette; ordinary text
-- (including text-presentation characters such as © without U+FE0F) uses the
-- current text color.

canvas.reset(640, 480)
canvas.speed(0)
flipon(60)

local W, H = canvas.w(), canvas.h()
local TOP, BOTTOM = 128, H - 52
local DT = 1 / 60

local themes = {
    {
        name = "Smileys",
        items = { "😀", "😂", "🥳", "😍", "🤩", "😎" },
    },
    {
        name = "Animals",
        items = { "🐶", "🐱", "🦊", "🐸", "🐼", "🦄" },
    },
    {
        name = "Food",
        items = { "🍎", "🍕", "🍩", "🍓", "🍔", "🍦" },
    },
    {
        name = "Travel",
        items = { "🚀", "🚗", "🌍", "🏝️", "✈️", "🏰" },
    },
    {
        name = "Sequences",
        items = {
            "👨‍👩‍👧‍👦", "🇨🇦", "🇫🇷", "1️⃣", "👍🏽", "🏳️‍🌈",
        },
    },
    {
        name = "Text vs Color",
        items = { "©", "©️", "❤", "❤️", "™", "™️" },
    },
}

local theme = 1
local pieces = {}

local function random_item()
    local list = themes[theme].items
    return list[math.random(#list)]
end

local function make_piece(glyph, x, y)
    local size = 28 + math.random() * 26
    text.attributes { size = size }
    local w, h = text.measure(glyph)
    local speed = 50 + math.random() * 70
    local angle = math.random() * math.pi * 2
    return {
        text = glyph,
        x = x,
        y = y,
        vx = math.cos(angle) * speed,
        vy = math.sin(angle) * speed,
        size = size,
        w = w,
        h = h,
    }
end

local function spawn(glyph, x, y)
    local piece = make_piece(glyph, x, y)
    local min_x, max_x = piece.w * 0.5 + 10, W - piece.w * 0.5 - 10
    local min_y, max_y = TOP + piece.h * 0.5, BOTTOM - piece.h * 0.5
    piece.x = math.max(min_x, math.min(max_x, x))
    piece.y = math.max(min_y, math.min(max_y, y))

    if #pieces >= 16 then
        table.remove(pieces, 1)
    end
    table.insert(pieces, piece)
end

local function set_theme(index)
    theme = ((index - 1) % #themes) + 1
    pieces = {}
    for _ = 1, 9 do
        spawn(
            random_item(),
            70 + math.random() * (W - 140),
            TOP + 40 + math.random() * (BOTTOM - TOP - 80)
        )
    end
end

local function update()
    for _, piece in ipairs(pieces) do
        piece.x = piece.x + piece.vx * DT
        piece.y = piece.y + piece.vy * DT

        local min_x, max_x = piece.w * 0.5 + 10, W - piece.w * 0.5 - 10
        local min_y, max_y = TOP + piece.h * 0.5, BOTTOM - piece.h * 0.5
        if piece.x < min_x then
            piece.x = min_x
            piece.vx = math.abs(piece.vx)
        elseif piece.x > max_x then
            piece.x = max_x
            piece.vx = -math.abs(piece.vx)
        end
        if piece.y < min_y then
            piece.y = min_y
            piece.vy = math.abs(piece.vy)
        elseif piece.y > max_y then
            piece.y = max_y
            piece.vy = -math.abs(piece.vy)
        end
    end
end

local function draw()
    clear()

    pen("#cbd5e1", 2)
    line(28, 102, W - 28, 102)

    text.attributes { size = 38, weight = 700, color = "#0f172a" }
    text.draw("Color Emoji", 28, 18)

    text.attributes { size = 16, weight = 400, color = "#64748b" }
    text.draw(
        themes[theme].name .. "  -  " .. #pieces .. " floating",
        30,
        72
    )

    for _, piece in ipairs(pieces) do
        text.attributes { size = piece.size, color = "#1f2937" }
        text.draw(piece.text, piece.x - piece.w * 0.5, piece.y - piece.h * 0.5)
    end

    text.attributes { size = 14, color = "#94a3b8" }
    text.draw(
        "Click or Space: add    Left/Right or 1-6: theme    R: reset    Q: quit",
        30,
        H - 34
    )
end

set_theme(1)

local quit = false
while not key("q") and not quit do
    if gpdown("start") then
        quit = true
    end
    if keydown("left") or gpdown("left") then
        set_theme(theme - 1)
    elseif keydown("right") or gpdown("right") then
        set_theme(theme + 1)
    end
    for index = 1, #themes do
        if keydown(tostring(index)) then
            set_theme(index)
        end
    end

    if keydown("r") then
        set_theme(theme)
    end

    local mx, my = mouse()
    if mouseclick("left") then
        spawn(random_item(), mx, my)
    end
    if keydown("space") or gpdown("abutton") then
        spawn(random_item(), W * 0.5, (TOP + BOTTOM) * 0.5)
    end

    update()
    draw()
    flip()
end
