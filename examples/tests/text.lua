-- version 1
-- text.lua — advanced text.* API and variable-font axes
flipon(30)
clear()
pen("black")

text.attributes{ size = 34, weight = 700, line_height = 1.25 }
text.at(40, 40)
text.println("Crayon Text Engine")
text.println("Noto Sans Mono variable font", { size = 20, weight = 400 })

-- Weight axis matrix
local y = 140
for w = 100, 900, 200 do
    text.draw("weight " .. w, 40, y, { size = 22, weight = w })
    y = y + 34
end

-- Width / italic / underline
text.draw("condensed", 420, 140, { size = 26, width = 62.5 })
text.draw("normal",    420, 180, { size = 26, width = 100 })
text.draw("italic",    420, 220, { size = 26, italic = true })
text.draw("underline", 420, 260, { size = 26, underline = true })

-- Measure and center at the bottom
local label = "centered by measure"
local w, h = text.measure(label, { size = 24 })
text.draw(label, (canvas.w() - w) / 2, canvas.h() - h - 40,
          { size = 24, color = "crimson" })

flip()
flipoff()
