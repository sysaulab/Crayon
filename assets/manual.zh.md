# Crayon 手册

**Crayon** 是一个画画程序，适合想画图、也想让图动起来的人。你通过写**程序**来画画：程序就是一张 Crayon 从上到下照着做的指令清单。

这本手册从最基础的内容开始，最后会做一个会动的小场景：一座房子、太阳，还有向你挥手的家人。

按 **ESC** 翻页，看看你的画。再按一次 **ESC** 回到编辑器。

---

## 1. 程序是一串指令

程序就像一份食谱。每一行告诉 Crayon 做一件事。顺序很重要：如果你在天空之后画太阳，太阳就会盖在天空上面。

在编辑器里试试下面这些，然后按 ESC：

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`清空` 填满页面。`画笔` 选择颜色。`实心圆` 画一个实心圆。

## 2. 形状

Crayon 有简单的绘图命令。大多数命令使用像素坐标。画布**宽 1600 像素**、**高 1200 像素**。左上角是 `0 0`；x 向右增大，y 向下增大。

| 命令 | 画什么 |
|---|---|
| `线 x1 y1 x2 y2` | 一条直线 |
| `圆 cx cy r` | 圆的轮廓 |
| `实心圆 cx cy r` | 实心圆 |
| `椭圆 cx cy rx ry` | 椭圆的轮廓（需要 API 版本 2 的项目） |
| `实心椭圆 cx cy rx ry` | 实心椭圆（需要 API 版本 2 的项目） |
| `矩形 x y w h` | 矩形的轮廓 |
| `实心矩形 x y w h` | 实心矩形 |
| `多边形 x1 y1 x2 y2 ...` | 闭合轮廓 |
| `实心多边形 x1 y1 x2 y2 ...` | 实心图形 |
| `点 x y` | 一个实心点 |
| `墨点 x y` | 一个淡色点 |

每个绘图命令还可以在最后带一个可选颜色，例如
`圆 400 300 100 red` 或 `实心矩形 100 100 300 200 coral`。不写颜色时使用当前画笔的颜色。

下面是一座简单的房子：

```crayon

pen brown
fullrectangle 550 600 400 300
pen red
fullpolygon 520 600 750 420 980 600
pen black
fullrectangle 700 760 100 140
pen lightyellow
fullrectangle 590 670 80 80
fullrectangle 830 670 80 80
```

## 3. 颜色

使用 X11 颜色名，例如 `red`、`skyblue`、`lightyellow` 或 `light goldenrod yellow`。带空格的名称需要加引号。也可以使用十六进制颜色：`#f00` 是红色，`#FF0000` 也是同一种红色。

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. 变量和数学

**变量**会记住一个值，方便以后使用。这样图画就更容易修改。

```crayon

cx = 800
cy = 600
r = 120
pen orange
fullcircle cx cy r
```

你可以用 `+`、`-`、`*` 和 `/` 做计算：

```crayon

x1 = 300
x2 = x1 + 500
pen blue
line x1 900 x2 900
```

## 5. 做判断

`如果` 只在某个条件为真时执行一些行。`否则` 在其他情况下执行另一些行。`结束` 关闭 `如果`。

```crayon

score = 7
if score > 5 then
  pen green
  drawtext "太棒了！"
else
  pen red
  drawtext "再试一次"
end
```

## 6. 重复

`循环` 会重复里面的行，直到有东西让它停下。`跳出` 离开循环。`结束` 关闭循环。

```crayon

pen blue
x = 100
loop
  fullcircle x 300 20
  x = x + 60
  if x > 1000 then
    break
  end
end
```

## 7. 用翻页做动画

Crayon 可以像翻页动画书一样显示一帧帧画面。`开动画` 启动翻页动画。每次调用 `翻页`，Crayon 就会显示当前的画，然后等下一帧。`关动画` 停止。

```crayon

flipon 30
frame = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + frame * 8 300 80
  frame = frame + 1
  if frame > 100 then
    break
  end
  flip
end
flipoff
```

`开动画` 后面的数字是帧率：每秒 30 帧。

如果一个 `循环` 运行超过 2 秒还没有 `翻页`，Crayon 会把它停下并显示错误。请在动画循环里加入 `翻页`，或者让循环更早结束。

## 8. 完整场景：房子、太阳和家人

现在把一切放在一起。这个程序画一座房子、一个太阳和三个人。太阳从天空走过，人们挥着手。

```crayon

flipon 30
frame = 0
sunx = 250

loop
  clear skyblue

  -- 太阳和光线
  pen yellow
  fullcircle sunx 240 90
  line sunx - 140 240 sunx - 100 240
  line sunx + 100 240 sunx + 140 240
  line sunx 100 sunx 140
  line sunx 340 sunx 380
  line sunx - 100 140 sunx - 70 170
  line sunx + 100 140 sunx + 70 170
  line sunx - 100 340 sunx - 70 310
  line sunx + 100 340 sunx + 70 310

  -- 地面
  pen green
  fullrectangle 0 900 1600 300

  -- 房子
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- 人们
  wave = frame % 20

  pen black
  fullcircle 1120 760 35
  line 1120 795 1120 910
  line 1120 910 1090 990
  line 1120 910 1150 990

  fullcircle 1320 740 35
  line 1320 775 1320 900
  line 1320 900 1290 980
  line 1320 900 1350 980

  fullcircle 1220 850 25
  line 1220 875 1220 960
  line 1220 960 1200 1010
  line 1220 960 1240 1010

  -- 挥动的手臂
  if wave < 10 then
    line 1120 830 1070 780
    line 1120 830 1170 830
    line 1320 810 1270 760
    line 1320 810 1370 810
    line 1220 900 1190 860
    line 1220 900 1250 870
  else
    line 1120 830 1070 830
    line 1120 830 1170 780
    line 1320 810 1270 810
    line 1320 810 1370 760
    line 1220 900 1190 870
    line 1220 900 1250 860
  end

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  flip
end
```

太阳会动，是因为 `sunx` 每一帧都在改变。手臂会动，是因为 `wave` 在两种姿势之间交替。`循环` 不断画出新的帧，`翻页` 把它们显示出来。

## 9. 文字

`绘制文字` 在光标处写字，然后移到下一行：

```crayon

pen black
drawtext "你好！"
drawtext "Crayon 也会写字。"
```

文字样式是 `粗体`、`斜体`、`下划线`、`细`、`特粗`、`压缩` 和 `扩展` 这样的词。

```crayon

drawtext "大新闻" bold
drawtext "悄悄话" italic
```

彩色 emoji 也可以使用，并保留自己的颜色：`绘制文字 "Hi 😀🇨🇦1️⃣"`。emoji 家庭、旗帜、键帽和肤色都会作为一个形状绘制。

中文、日文和韩文也可以使用：`绘制文字 "你好 こんにちは 안녕하세요"`。汉字使用中文字体，假名使用日文字体，谚文使用韩文字体。

项目也可以显示图片。`drawimage "assets/picture.png" 100 100 320 240` 会把本地图片按蜡笔线条的顺序盖到画上。图片和画一样落在纸上，如果文件缺失或损坏，会显示一个带红 X 的黑框，而不会让程序停止。图片在 API 版本 2 的项目中可用；单独的脚本仍使用版本 1。

## 10. 出错的时候

程序有错误时，Crayon 会告诉你文件和行号，并翻回编辑器，把那行标出来。

常见错误：

| 错误 | 怎么办 |
|---|---|
| `画笔 blurple` | 使用真实的 X11 颜色名或十六进制颜色 |
| `线 10 20` | `线` 需要四个数字 |
| `圆` | `圆` 需要三个数字 |
| 少了 `结束` | 每个 `循环` 和 `如果` 都要用 `结束` 关闭 |
| 循环停不下来 | 用 `跳出` 离开，或者在动画循环里加入 `翻页` |

`帮助` 命令会显示命令列表。在编辑器里，`帮助("圆")` 会显示某个命令的详细说明。

## 11. 接下来做什么

试着改变颜色、房子大小或太阳的速度。再添加一些人、星星或云。等你熟练了，还可以写 `.lua` 脚本，那里可以使用完整的 Lua 语言。

大多数脚本是**独立脚本**：一个 `.crayon` 或 `.lua` 文件单独运行。独立脚本始终使用 API 版本 1 和英文的命令与关键字名称。**项目**是一个 `.crapp` 文件，其中包含脚本、图片和清单。清单的 `api_version` 字段选择项目的 API 版本（1 或 2），并可以通过 `[localization.language]` 为命令和关键字提供翻译后的名称。**详细信息**选项卡显示 API 版本和语言区域；在应用处于另一种语言时创建的新项目会带有相应的翻译词汇。


**祝你画得开心！**
