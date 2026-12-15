-- version 1
-- Stress test for the minimal .crayon subset
-- Covers: flat commands, math, colors, escapes, and basic loop / if control flow

flipon(60)

cx = 400
cy = 300

-- Unary minus, grouping, string concat, and comparisons
offset = -25
radius = ( offset + 75 ) * 2 - 10
tag = "test-" .. "v1"
is_wide = cx >= 200 and cy > 0

-- Colors: bare X11, quoted multi-word, 3-digit hex, 6-digit hex
pen("red", 3)
pen("light goldenrod yellow", 12)
pen("#f00")
pen("#00FFAA", 6)

-- Optional color arguments and grouped coordinate arguments
dot(cx, cy)
dot(( cx + 20 ), cy, "#0f0")
dot(( cx - 20 ), cy, "royalblue")
plot(( cx + 40 ), cy)
blot(( cx - 40 ), cy)
fullcircle(cx, cy, 30)
fullcircle(( cx + 90 ), cy, 24, "#123456")
fullarc(cx, cy, 60, 0, 135)
fullarc(cx, cy, 60, 180, 270, "medium slate blue")
arc(cx, cy, 80, 0, 90)
circle(cx, cy, radius)
floodfill(cx, cy)

-- Escaped spaces, quoted strings, and optional duration
playmusic("my song.mid")
playsound("pop.wav")
playsound("click sound.wav")
playnote("C4")
playnote(440, 0.15)

-- Loop with continue, break, and nested if / elseif / else
step = 0
while true do
    step = step + 1
    clear()

    if key("space") then
        playsound("pop.wav")
        if step % 2 == 0 then
            goto __continue_1
        end
    end

    if step > 10 or key("escape") then
        break
    end

    if step < 3 then
        pen("#abc", 2)
        dot(( cx + step * 10 ), cy)
    elseif step < 7 then
        pen("cyan", 4)
        line(cx, cy, ( cx + 40 ), ( cy + offset ))
    else
        pen("dark orange", 8)
        rectangle(( cx - 50 ), ( cy - 50 ), 100, 100)
        fullrectangle(( cx - 20 ), ( cy - 20 ), 40, 40)
    end

    flip()
  ::__continue_1:: end

savepng("stress_output.png")
flipoff()
