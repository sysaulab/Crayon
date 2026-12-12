-- =============================================================
--  CRAYON API DEMO
--  Six scenes that exercise the entire Crayon API surface.
--
--  Global:  Left/Right/A/D (or gamepad) scene nav • 1..6 jump
--           H help • S save_png • R canvas.reset • Tab canvas.speed • Q quit
--  Scene 3 (flood fill): Left-click / Space add fill • C clear fills
--  Scene 6 (audio): M play • P pause • X stop • L loop • T tempo • V vol
--                   Y playmusic • U playsound • Space playnote
--                   Z/C/B sample pads • Enter start voice • Backspace stop
--                   Up/Down pitch voice • N volume voice
-- =============================================================

fps(60)
flip_on(60)

-- ----------------------------------------------------------------
-- Helpers
-- ----------------------------------------------------------------
local function hsv_hex(h, s, v)
    h = h % 1
    local i = math.floor(h * 6)
    local f = h * 6 - i
    local p, q, t = v*(1-s), v*(1-f*s), v*(1-(1-f)*s)
    local r, g, b
    i = i % 6
    if     i == 0 then r,g,b = v,t,p
    elseif i == 1 then r,g,b = q,v,p
    elseif i == 2 then r,g,b = p,v,t
    elseif i == 3 then r,g,b = p,q,v
    elseif i == 4 then r,g,b = t,p,v
    else                r,g,b = v,p,q end
    return string.format("#%02x%02x%02x",
        math.floor(r*255), math.floor(g*255), math.floor(b*255))
end

-- ----------------------------------------------------------------
-- Scene 1 — primitives grid
-- ----------------------------------------------------------------
local function scene_primitives()
    local W, H = canvas.w(), canvas.h()
    local pad, cols, rows = 14, 3, 3
    local cw = (W - pad*(cols+1)) / cols
    local ch = (H - pad*(rows+1)) / rows

    local cells = {
        function(x,y,w,h) pen("black",2);  line(x+8, y+h-8, x+w-8, y+8) end,
        function(x,y,w,h) pen("blue",2);   arc(x+w/2, y+h/2, math.min(w,h)/2-8, 0, 270) end,
        function(x,y,w,h) pen("green",2);  circle(x+w/2, y+h/2, math.min(w,h)/2-8) end,
        function(x,y,w,h) pen("orange",2); rectangle(x+10, y+10, w-20, h-20) end,
        function(x,y,w,h) pen("purple",1); fullrectangle(x+12, y+12, w-24, h-24) end,
        function(x,y,w,h) fullcircle(x+w/2, y+h/2, math.min(w,h)/2-8, "crimson") end,
        function(x,y,w,h) fullarc(x+w/2, y+h/2, math.min(w,h)/2-8, 0, 135, "skyblue") end,
        function(x,y,w,h) -- dot & plot
            for i = 0, 11 do
                local t = i / 11
                dot (x+10+t*(w-20), y+10+t*(h-20), "tomato")
                plot(x+10+t*(w-20), y+h-10-t*(h-20), "navy")
            end
        end,
        function(x,y,w,h) -- blot texture
            pen("seagreen", 6)
            for i = 0, 23 do
                local t = i / 23
                blot(x+10+t*(w-20),
                     y + h/2 + math.sin(t*math.pi*2) * (h/4 - 6))
            end
        end,
    }

    local i = 0
    for r = 0, rows-1 do for c = 0, cols-1 do
        i = i + 1
        local x, y = pad + c*(cw+pad), pad + r*(ch+pad)
        pen("gray30", 1); rectangle(x, y, cw, ch)
        cells[i](x, y, cw, ch)
    end end
end

-- ----------------------------------------------------------------
-- Scene 2 — pen thickness + named / hex colours
-- ----------------------------------------------------------------
local function scene_pen()
    local W, H = canvas.w(), canvas.h()
    local half = W / 2

    for i = 1, 12 do                              -- thickness()
        pen("black"); thickness(i)
        local y = 20 + ((i-1)/11) * (H - 40)
        line(20, y, half - 20, y)
    end

    local colors = {
        "red","orange","yellow","green","blue","purple","skyblue","pink",
        "light goldenrod yellow","gray42",
        "#f00","#0f0","#00f","#abc","#FF8800","#8800FF",
    }
    local nc, nr = 4, math.ceil(#colors / 4)
    local sw, sh = (half - 30) / nc, (H - 40) / nr
    for i, name in ipairs(colors) do
        local c, r = (i-1) % nc, math.floor((i-1)/nc)
        fullcircle(half + 10 + c*sw + sw/2, 20 + r*sh + sh/2,
                   math.min(sw, sh)/2 - 4, name)
    end
end

-- ----------------------------------------------------------------
-- Scene 3 — interactive flood_fill
-- ----------------------------------------------------------------
local flood_fills   = {}
local flood_palette = {"red","orange","yellow","green","blue","purple","skyblue","pink"}
local flood_primed  = false

local function scene_flood()
    local W, H = canvas.w(), canvas.h()

    if not flood_primed then
        flood_primed = true
        for i = 1, 4 do
            flood_fills[#flood_fills+1] = {x = W*(i-0.5)/4, y = H/2, n = #flood_fills}
        end
    end

    if mouse_click("left") and #flood_fills < 30 then
        local mx, my = mouse()
        flood_fills[#flood_fills+1] = {x = mx, y = my, n = #flood_fills}
    end
    if keydown("space") and #flood_fills < 30 then
        flood_fills[#flood_fills+1] = {x = W/2, y = H/2, n = #flood_fills}
    end
    if keydown("c") then flood_fills = {} end

    pen("black", 2)
    for i = 0, 4 do line(W*i/4, 0, W*i/4, H) end
    for j = 0, 3 do line(0, H*j/3, W, H*j/3) end
    circle(W/2, H/2, math.min(W,H)*0.15)

    for _, f in ipairs(flood_fills) do
        pen(flood_palette[(f.n % #flood_palette) + 1], 1)
        flood_fill(f.x, f.y)
    end

    local mx, my = mouse()
    pen("black", 1)
    line(mx-10, my, mx+10, my); line(mx, my-10, mx, my+10)
end

-- ----------------------------------------------------------------
-- Scene 4 — input & gamepad visualisation
-- ----------------------------------------------------------------
local input_keys = {
    "a","b","c","d","e","f","g","h","i","j","k","l","m",
    "n","o","p","q","r","s","t","u","v","w","x","y","z",
    "0","1","2","3","4","5","6","7","8","9",
    "left","right","up","down","space","enter","tab",
    "shift","ctrl","alt","escape","backspace",
}
local input_gp_buttons = {"a","b","x","y","up","down","left","right",
                          "start","select","lt","rt"}
local input_flash_until = 0

local function scene_input()
    local W, H = canvas.w(), canvas.h()

    -- keyup() demo: flash border when Space is released
    if keyup("space") then input_flash_until = os.clock() + 0.25 end
    if os.clock() < input_flash_until then
        pen("orange", 3); rectangle(3, 3, W-6, H-6)
    end

    local sz, gap, col, row = 14, 3, 0, 0
    for _, k in ipairs(input_keys) do
        local x, y = 10 + col*(sz+gap), 10 + row*(sz+gap)
        if key(k) then pen("dodgerblue",1); fullrectangle(x, y, sz, sz)
        else             pen("gray40", 1);  rectangle(x, y, sz, sz) end
        col = col + 1
        if col >= 13 then col = 0; row = row + 1 end
    end

    local mx, my = mouse()
    pen("red", 1)
    line(mx-15, my, mx+15, my); line(mx, my-15, mx, my+15)
    circle(mx, my, 8)
    if mouse_down("left")   then fullcircle(mx-25, my+25, 7, "red")   end
    if mouse_down("right")  then fullcircle(mx+25, my+25, 7, "blue")  end
    if mouse_down("middle") then fullcircle(mx,    my+40, 7, "green") end

    if gpconnected() then
        for i, b in ipairs(input_gp_buttons) do
            local x = 10 + (i-1) * 20
            if gpdown(b) then pen("red",1);    fullrectangle(x, H-40, 16, 16)
            elseif gpup(b) then pen("yellow",1); fullrectangle(x, H-40, 16, 16)
            elseif gp(b)   then pen("green",1);  fullrectangle(x, H-40, 16, 16)
            else               pen("gray40",1);  rectangle(x, H-40, 16, 16) end
        end
        local ax, ay = gpaxis("leftx"), gpaxis("lefty")
        pen("gray40", 1); circle(W-70, H-70, 36)
        fullcircle(W-70 + ax*30, H-70 + ay*30, 7, "purple")
    end
end

-- ----------------------------------------------------------------
-- Scene 5 — flipbook animation, blot trails, hex colours
-- ----------------------------------------------------------------
local anim = {t = 0}

local function scene_anim()
    local W, H = canvas.w(), canvas.h()
    anim.t = anim.t + 1/60

    local function ball_pos(t)
        return math.abs((t*220) % (2*W) - W),
               H - 40 - math.abs(math.sin(t*2)) * (H - 100)
    end

    pen("orange", 3)
    for i = 1, 15 do
        local t = anim.t - i*0.02
        if t < 0 then break end
        blot(ball_pos(t))
    end

    local bx, by = ball_pos(anim.t)
    fullcircle(bx, by, 12, "red")
    dot(bx, H-10, "gray40")

    for i = 1, 16 do
        local a = anim.t * (0.3 + i*0.04) + i*math.pi/8
        local r = 40 + i*10
        dot(W/2 + math.cos(a)*r, H/2 + math.sin(a)*r,
            hsv_hex((i/16 + anim.t*0.1) % 1, 1, 1))
    end
end

-- ----------------------------------------------------------------
-- Scene 6 — audio
-- ----------------------------------------------------------------
local audio = {
    music_ok  = false,
    sounds    = {},
    voice     = nil,
    voice_vol = 1.0,
    looping   = false,
    tempo = {1.0, 0.75, 1.25, 1.5, 0.5}, tempo_idx = 1,
    vol   = {1.0, 0.75, 0.5, 0.25},      vol_idx   = 1,
}

local function audio_init()
    audio.music_ok = pcall(music.load, "assets/demo.mid")
    local keys  = {"z","c","b"}
    local paths = {"assets/beep.wav","assets/boom.wav","assets/coin.wav"}
    for i, p in ipairs(paths) do
        local ok, id = pcall(sound.load, p)
        if ok then audio.sounds[#audio.sounds+1] = {id = id, key = keys[i]} end
    end
    pcall(music.loop, false)
    pcall(music.volume, 1.0)
    pcall(music.tempo, 1.0)
    print(("[audio] music=%s samples=%d")
          :format(tostring(audio.music_ok), #audio.sounds))
end

local function scene_audio()
    local W, H = canvas.w(), canvas.h()

    if audio.music_ok then
        if keydown("m") then pcall(music.play)  end
        if keydown("p") then pcall(music.pause) end
        if keydown("x") then pcall(music.stop)  end
        if keydown("l") then
            audio.looping = not audio.looping
            pcall(music.loop, audio.looping)
        end
        if keydown("t") then
            audio.tempo_idx = (audio.tempo_idx % #audio.tempo) + 1
            pcall(music.tempo, audio.tempo[audio.tempo_idx])
        end
        if keydown("v") then
            audio.vol_idx = (audio.vol_idx % #audio.vol) + 1
            pcall(music.volume, audio.vol[audio.vol_idx])
        end
    end

    if keydown("y") then pcall(playmusic, "assets/demo.mid") end
    if keydown("u") then
        if audio.sounds[1] then pcall(playsound, audio.sounds[1].id)
        else                    pcall(playsound, "assets/beep.wav") end
    end
    if keydown("space") then pcall(playnote, "C4", 0.3) end

    for _, s in ipairs(audio.sounds) do
        if keydown(s.key) then
            pcall(sound.play, s.id, {volume = 0.8, pitch = 1.0})
        end
    end

    if keydown("enter") and audio.sounds[1] then
        if audio.voice then pcall(sound.stop, audio.voice) end
        local ok, v = pcall(sound.start, audio.sounds[1].id,
                            {volume = 0.4, pitch = 1.0, loop = true})
        audio.voice = ok and v or nil
    end
    if keydown("backspace") and audio.voice then
        pcall(sound.stop, audio.voice); audio.voice = nil
    end
    if audio.voice then
        if keydown("up")   then pcall(sound.pitch,  audio.voice, 1.25) end
        if keydown("down") then pcall(sound.pitch,  audio.voice, 0.80) end
        if keydown("n") then
            audio.voice_vol = audio.voice_vol - 0.2
            if audio.voice_vol < 0.1 then audio.voice_vol = 1.0 end
            pcall(sound.volume, audio.voice, audio.voice_vol)
        end
    end

    local playing = false
    if audio.music_ok then
        local ok, v = pcall(music.playing); if ok then playing = v end
    end

    pen(playing and "green" or "gray30", 1)
    fullrectangle(0, 0, W, 22)
    if audio.looping then fullcircle(W-24, 11, 6, "orange") end
    if audio.voice   then fullcircle(W-48, 11, 6, "red")    end

    for i, s in ipairs(audio.sounds) do
        local x, y = 20 + (i-1)*55, H-70
        if key(s.key) then pen("dodgerblue",1); fullrectangle(x+2, y+2, 41, 41)
        else               pen("gray40", 1);    rectangle(x, y, 45, 45) end
    end

    local t, amp = os.clock(), (playing and 30 or 8)
    for i = 0, 40 do
        local x = 20 + i * (W-40) / 40
        local y = H/2 + math.sin(i*0.5 + t*4) * amp
        dot(x, y, hsv_hex((i/40 + t*0.1) % 1, 1, 1))
    end
end

-- ----------------------------------------------------------------
-- Scene registry / navigation
-- ----------------------------------------------------------------
local scenes, scene_index = {}, 1
local function add_scene(name, draw) scenes[#scenes+1] = {name = name, draw = draw} end

add_scene("primitives",  scene_primitives)
add_scene("pen & colors", scene_pen)
add_scene("flood fill",  scene_flood)
add_scene("input",       scene_input)
add_scene("animation",   scene_anim)
add_scene("audio",       scene_audio)

local function goto_scene(n) scene_index = ((n - 1) % #scenes) + 1 end

local function draw_scene_indicator()
    local W, H = canvas.w(), canvas.h()
    local gap = 14
    local x0 = W/2 - (#scenes-1) * gap / 2
    pen("gray50", 1)
    for i = 1, #scenes do
        local x = x0 + (i-1) * gap
        if i == scene_index then fullcircle(x, H-12, 4, "black")
        else                     circle(x, H-12, 3) end
    end
end

-- ----------------------------------------------------------------
-- Main loop
-- ----------------------------------------------------------------
local speed_levels = {0, 2, 4, 6, 8, 10}
local speed_idx = 1
canvas.speed(speed_levels[speed_idx])

audio_init()

local nav_cooldown, save_requested = 0, false

while true do
    -- nav (hold-repeat)
    nav_cooldown = math.max(0, nav_cooldown - 1)
    if nav_cooldown == 0 then
        if     key("right") or key("d") or gp("right") or gp("a") then
            goto_scene(scene_index + 1); nav_cooldown = 12
        elseif key("left")  or key("a") or gp("left")             then
            goto_scene(scene_index - 1); nav_cooldown = 12
        end
    end
    for i = 1, #scenes do
        if keydown(tostring(i)) then goto_scene(i) end
    end

    if keydown("q") then break end
    if keydown("h")      then pcall(help, scenes[scene_index].name) end
    if keydown("r")      then canvas.reset(canvas.w(), canvas.h()) end
    if keydown("tab")    then
        speed_idx = (speed_idx % #speed_levels) + 1
        canvas.speed(speed_levels[speed_idx])
    end
    if keydown("s")      then save_requested = true end

    clear()
    scenes[scene_index].draw()
    draw_scene_indicator()

    if save_requested then
        local path = "crayon_demo_scene" .. scene_index .. ".png"
        local ok, err = pcall(save_png, path)
        print(ok and ("saved " .. path) or ("save_png failed: " .. tostring(err)))
        save_requested = false
    end

    flip()
end

flip_off()
print("demo exited")