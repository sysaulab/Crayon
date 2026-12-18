-- version 1
-- paint.lua — Interactive Crayon paint program with color palette & graphical width picker
flipon(60)

local W = canvas.w()
local H = canvas.h()

local palette = {
    "black", "red", "green", "blue", "yellow",
    "orange", "purple", "pink", "brown", "white"
}
local idx = 1
local radius = 6
local min_radius = 1
local max_radius = 24

local strokes = {}
local current = nil
local dragging_width = false

-- Top toolbar layout
local bar_h = 52
local swatch_size = 40
local swatch_gap = 0
local swatch_y = 6

local function get_swatch_rect(i)
    local x = 10 + (i - 1) * (swatch_size + swatch_gap)
    return x, swatch_y, swatch_size, swatch_size
end

local function get_width_bar_rect()
    local palette_end = 10 + #palette * (swatch_size + swatch_gap) + 14
    local bar_w = math.max(120, math.min(240, W - palette_end - 24))
    local bar_x = math.min(palette_end, math.max(10, W - bar_w - 14))
    return bar_x, 8, bar_w, bar_h - 16
end

local function point_in_rect(px, py, rx, ry, rw, rh)
    return px >= rx and px <= rx + rw and py >= ry and py <= ry + rh
end

local function set_radius(r)
    radius = math.max(min_radius, math.min(max_radius, math.floor(r + 0.5)))
    pen(palette[idx], radius)
end

local function set_color(i)
    idx = i
    pen(palette[idx], radius)
end

local function redraw_scene()
    clear()

    -- Draw all completed and in-progress strokes
    for _, s in ipairs(strokes) do
        pen(s.color, s.radius)
        if #s.points == 1 then
            plot(s.points[1].x, s.points[1].y)
        else
            for i = 1, #s.points - 1 do
                local a = s.points[i]
                local b = s.points[i + 1]
                line(a.x, a.y, b.x, b.y)
            end
        end
    end

    if current ~= nil and #current.points > 0 then
        pen(current.color, current.radius)
        if #current.points == 1 then
            plot(current.points[1].x, current.points[1].y)
        else
            for i = 1, #current.points - 1 do
                local a = current.points[i]
                local b = current.points[i + 1]
                line(a.x, a.y, b.x, b.y)
            end
        end
    end

    -- Draw top bar background & divider
    pen("white", 1)
    fullrectangle(0, 0, W, bar_h)
    pen("black", 1)
    line(0, bar_h, W, bar_h)

    -- Draw color swatches: flush blocks with no outline; the selected swatch
    -- is marked by a small tab directly beneath it.
    for i, col in ipairs(palette) do
        local sx, sy, sw, sh = get_swatch_rect(i)
        pen(col, 1)
        fullrectangle(sx, sy, sw, sh)
        if i == idx then
            pen("black", 1)
            fullrectangle(sx, sy + sh + 2, sw, 3)
        end
    end

    -- Draw graphical brush-width bar + live preview circle
    local bx, by, bw, bh = get_width_bar_rect()
    pen("black", 1)
    rectangle(bx, by, bw, bh)

    local ratio = (radius - min_radius) / (max_radius - min_radius)
    local fill_w = math.max(2, math.floor(ratio * bw))
    pen(palette[idx], 1)
    fullrectangle(bx + 1, by + 1, math.min(bw - 1, fill_w), bh - 1)

    -- Tick marks at 1, 6, 12, 18, 24
    local ticks = {1, 6, 12, 18, 24}
    pen("black", 1)
    for _, t in ipairs(ticks) do
        local tr = (t - min_radius) / (max_radius - min_radius)
        local tx = bx + math.floor(tr * bw)
        line(tx, by + bh, tx, by + bh + 3)
    end

    -- Live brush size preview disk right beside the bar
    local preview_x = math.min(W - max_radius - 6, bx + bw + max_radius + 10)
    local preview_y = bar_h * 0.5
    pen("black", 1)
    circle(preview_x, preview_y, math.max(2, math.min(radius, (bar_h * 0.5) - 2)))
    fullcircle(preview_x, preview_y, math.max(1, math.min(radius, (bar_h * 0.5) - 3)), palette[idx])
end

set_radius(radius)

while true do
    -- Keyboard shortcuts: 1-9 and 0 for 10th color, [ / ] for radius
    for i = 1, math.min(9, #palette) do
        if keydown(tostring(i)) then
            set_color(i)
        end
    end
    if #palette >= 10 and keydown("0") then
        set_color(10)
    end
    if keydown("[") then set_radius(radius - 1) end
    if keydown("]") then set_radius(radius + 1) end

    local mx, my = mouse()
    local bx, by, bw, bh = get_width_bar_rect()

    -- Handle left click on toolbar vs canvas
    if mouseclick("left") then
        local clicked_swatch = false
        for i = 1, #palette do
            local sx, sy, sw, sh = get_swatch_rect(i)
            if point_in_rect(mx, my, sx, sy, sw, sh) then
                set_color(i)
                clicked_swatch = true
                break
            end
        end

        if not clicked_swatch and point_in_rect(mx, my, bx - 4, by - 2, bw + 8, bh + 8) then
            dragging_width = true
            local ratio = math.max(0, math.min(1, (mx - bx) / bw))
            set_radius(min_radius + ratio * (max_radius - min_radius))
        elseif not clicked_swatch and my > bar_h then
            current = {
                color = palette[idx],
                radius = radius,
                points = { { x = mx, y = my } }
            }
        end
    elseif mousedown("left") then
        if dragging_width then
            local ratio = math.max(0, math.min(1, (mx - bx) / bw))
            set_radius(min_radius + ratio * (max_radius - min_radius))
        elseif current ~= nil then
            local clamped_y = math.max(bar_h + 1, my)
            local last = current.points[#current.points]
            if not last or last.x ~= mx or last.y ~= clamped_y then
                table.insert(current.points, { x = mx, y = clamped_y })
            end
        end
    else
        dragging_width = false
        if current ~= nil then
            if #current.points > 0 then
                table.insert(strokes, current)
            end
            current = nil
        end
    end

    if mouseclick("right") then
        strokes = {}
        current = nil
        dragging_width = false
        clear()
    end

    redraw_scene()
    flip()
end
