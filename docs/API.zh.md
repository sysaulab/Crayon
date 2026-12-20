# Crayon API 参考

Crayon 运行的脚本可用的 Lua 全局量。脚本可以是 `.lua` 文件或 `.crayon` 文件（参见 `CRAYONLANG.md`）。在 macOS 上，本参考也可在 **帮助 > Lua API 参考** 下查看。

## 编辑器与翻页

每个文档都位于自己的窗口中，每个窗口都是一张纸。正面是图画；背面是该窗口脚本的编辑器。ESC 会让页面绕其垂直中心翻动，并带有一点透视效果。按 ESC 离开编辑器会在新页面上运行缓冲区，因此你能在正面看到结果。

- 在命令行传入的脚本会立即运行，并以图画一面朝上开始。编辑器保存其源代码。
- 没有脚本时，Crayon 会在编辑器的背面启动一个窗口，并附带一个小型入门程序。
- 新建 Crayon、新建 Lua、打开…，以及 Finder/`open` 文档都会各打开一个新窗口；打开已经打开的文件时，会改为聚焦其窗口。
- 只有获得焦点的窗口会运行 Lua、播放动画、播放音频并让其光标闪烁。未获得焦点的窗口会冻结在最后一帧，其音频也会停止；获得焦点后它们会继续。脚本创建的菜单跟随获得焦点的窗口。设置中的 **失去焦点时继续运行** 选项则允许每个窗口在 Crayon 是活动应用时继续运行（输入和菜单仍跟随焦点）。
- **Crayon > 设置…**（Cmd+,）会打开一个原生自动保存面板：纸张纹理、手柄、音频输出、编辑器文字大小、后台窗口行为，以及音乐/音效主音量。更改会立即应用于所有打开的窗口，并持久保存在 `~/Library/Application Support/Crayon/preferences.toml` 中。默认纸张在设置中标记为 **纸张**，但存储为 `subtle`；`--paper` 会为一次启动覆盖已保存的选择。
- 每个窗口都有自己的编辑器（行号、语法颜色、选择、撤销/重做、光标）和设置。编辑器一次编辑一个文件；没有标签页。**新建 Crayon** 和 **新建 Lua** 会在编辑器打开之前，在 `~/Documents/Crayon` 中创建一个唯一命名的文件（`untitled.crayon`、`untitled-2.crayon`、…），因此新文档已经有一个路径。在没有文档的情况下启动时，Crayon 会显示一个可调整大小的欢迎窗口，其中有“新建/打开/设置”、**在 Finder 中打开**（会打开用户脚本文件夹；在 Windows 和 Linux 上标记为 **打开文件夹**），以及两列：**你的脚本**（`Documents/Crayon`）和 **内置**（捆绑的游戏、教程和 Lua API 参考）。在 macOS 上，可写的用户脚本条目还有一个共享图标，会打开系统共享表。内置脚本是只读的；编辑其中一个会先将它及其 `<name>.*` 资源复制到 `Documents/Crayon`，然后编辑器切换到副本。
- 保存/另存为作用于获得焦点的窗口。共享…（macOS）会为可写用户脚本打开系统共享表，当缓冲区已修改时会先要求保存。重命名… 会打开一个停靠提示，并选中文件名（Enter 重命名，Esc 取消）；`.crayon`↔`.lua` 的更改会切换编辑器语言。删除… 会确认，移除脚本、其每个脚本的设置及其 `<script>.*` 资源，然后关闭窗口；这些命令只适用于 `Documents/Crayon` 中的可写脚本，其他情况下会被禁用；重命名会保留同级资源（`<script>.mid`、`<script>.gui.lua`、…）。关闭窗口会提议保存该窗口的编辑，然后关闭它。在 macOS 上，应用在没有窗口时仍继续运行（Dock/新建/打开会重新打开一个窗口）；其他平台在最后一个窗口关闭时退出。退出会为每个已修改窗口提示，并在取消时中止。
- 当一次运行失败时，该窗口会翻回其编辑器，出错的源代码行会被着色；解释会显示在该行正下方的全尺寸面板中。没有源代码行的错误会显示在底部停靠面板中。编译错误会让你留在编辑器中，而不是翻到空白图画。
- ESC 保留用于翻页，不会传递给脚本的 `key("escape")`。

`print` 和有效的 `help` 输出不会显示在窗口化编辑器中；对于命令行启动，它们只会打印到终端。有源代码行的错误显示在该行下方，所有其他错误显示在底部面板中。`help` 写入扁平的 `.crayon` 参考；仅限 Lua 的表主题（如 `menu`、`music`、`text.*` 和 `window`）会报告为错误。

编辑器的 **插入** 菜单提供颜色选择器和可搜索的 X11 调色板（两者均仅限 macOS），以及按 **图形**（图画）、**声音**（播放命令）、**动画**（翻页动画命令）和 **其他**（设置、文件、输入以及仅限 Lua 的 `text.*`/`canvas.*` 辅助函数）分组的语言构造和扁平 API 片段。片段遵循文档的语言和脚本词汇，替换选择内容，并一步撤销。

## 手册

在 macOS 上，**帮助 > Crayon 手册** 会在自己的窗口中打开一个可滚动的 Markdown 指南。它介绍编程，用表格和示例解释 `.crayon` 语言，并构建一个动画的房屋与家庭场景。手册窗口可以用 Cmd+W 关闭；文档窗口保持打开。

## API 版本管理与本地化


版本 1 使用当前名称（`floodfill`、`flipon`、`flipoff`、`savepng`、`mousedown`、`mouseclick`）以及有名称的手柄正面按键（`abutton`、`bbutton`、`xbutton`、`ybutton`、`cbutton`、`zbutton`）；旧的下划线拼写和单字母按键名不是别名。文档中记录的 `plot`/`rect`/`fullrect` 别名仍属于 v1。版本 2 添加了 `language()` 和 `cursor()` 调用、`ellipse`/`fullellipse` 命令（带仅限英文的 `oval`/`fulloval` 别名）、`playnote` 的 `attack`/`release` 包络参数以及图像 API；在版本 1 中这些名称未被保留，可以作为普通标识符使用。

托管项目可以在 `manifest.toml` 的 `[localization.language]` 表中声明一套词汇：规范词 -> 本地化词。这些别名适用于项目中的每个脚本，会从变量名中保留，并替换该概念的英文规范词。清单的 `locale` 字段仅作元数据。内置语言文件是应用 UI 的翻译，也是编辑器用来建议词汇的来源。颜色、音名和光标名称保持规范英文。扁平的 `.crayon` 帮助和 API 错误遵循项目词汇。

项目中的 `.lua` 脚本使用清单的 API 版本，但代码词仍仅限英文。它们保留真正的全局量，并包装在能感知版本的代理中，该代理会报告已移除的 API 名称，并暂不提供受版本限制的调用（例如版本 2 之前的 `language()` 或 `image`）。

内置 UI 语言有 `en`、`fr`、`es`、`it`、`de`、`ru`、`nl`、`pt`、`nb`、`sv`、`da`、`fi`、`zh`、`ja` 和 `ko`。本地化 `.crayon` 脚本仍会发出规范 Lua，因此 API 表和 Lua 行为不会改变。

`.crayon` 变量名可以使用非 ASCII 字符（例如西里尔文 `счёт`）。转译器会将它们替换为稳定的内部 `_cz_…` 名称，并在错误消息中恢复原始拼写；ASCII 名称和 `.lua` 脚本保持不变。

应用 UI 语言跟随 macOS 系统语言，可以在设置（**语言**）中选择，或通过 `--locale fr` 为一次启动覆盖。新项目使用应用语言生成本地化入门程序和相应的清单别名。语言文件是嵌入的，可以在 `~/Library/Application Support/Crayon/locales/*.toml` 中扩展或覆盖；参见 [LOCALIZATION.md](LOCALIZATION.md)。

## 错误

API 错误会报告脚本行、函数、参数以及期望的内容：

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

选项是严格的：布尔值必须是 `true` 或 `false`，数字必须是数字，未知选项名或值会报告出来，而不是被静默忽略。

## 图画

图画坐标和半径必须是有限值，并且在 ±1e9 范围内。线段和填充形状会被裁剪到画布内，因此极大的值不会阻塞应用；它们只会绘制可见的部分。

只要 `color` 是可选的，它就接受任何颜色名称或十六进制值，并默认为当前画笔颜色；`clear()` 是例外，未给出颜色时会清除为白色。

- `line(x1, y1, x2, y2[, color])` — 使用当前画笔绘制直线。
- `arc(cx, cy, r, start_deg, end_deg[, color])` — 弧线。0° 朝右，90° 朝下。
- `circle(cx, cy, r[, color])` — 圆形轮廓。
- `ellipse(cx, cy, rx, ry[, angle][, color])` — 椭圆轮廓，水平半径为 `rx`，垂直半径为 `ry`。`oval` 是仅限英文的别名（API 版本 2）。
- `rectangle(x, y, w, h[, color])` — 矩形轮廓。
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — 经过各点的闭合多边形轮廓；相邻点相连，最后一个点连回第一个点。至少需要 3 对 `(x, y)`，且参数数量必须为偶数。
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — 使用奇偶规则填充的多边形。它填充实心区段（类似 `fullrectangle`），而不是使用淡淡的蜡笔笔刷，因此大形状仍不透明且开销低。至少需要 3 对 `(x, y)`。
- `fullrectangle(x, y, w, h[, color])` — 实心矩形。
- `fullcircle(cx, cy, r[, color])` — 实心圆。
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — 实心椭圆，水平半径为 `rx`，垂直半径为 `ry`。`fulloval` 是仅限英文的别名（API 版本 2）。
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — 实心扇形。
- `dot(x, y, color?)` — 在标准蜡笔不透明度（85%）下绘制一个实心圆点，使用当前画笔宽度。
- `plot(x, y, color?)` — `dot` 的别名（为兼容性保留）。
- `blot(x, y[, color])` — 使用当前画笔留下一个淡淡的笔刷印记。重复调用可构建你自己的纹理笔触；`line`、`circle`、`arc` 和 `ellipse` 都是由这些印记序列构成的。（这是 `plot` 旧有的行为。）
- `floodfill(x, y[, color])` — 填充连续区域。
- `clear([color])` — 清除当前页面，可选地用某种颜色填充。

## 图像（API 版本 2，仅限托管项目）

图像是 `.crapp` 项目内的本地文件。它们在绘制调用时合成到蜡笔画布中，因此按源码顺序与线条、填充和文本交错；随后纸张纹理乘到整个页面上。支持的格式有 PNG、JPEG、GIF（第一帧）、BMP 和 WebP。路径先相对于入口文件所在文件夹解析，再相对于项目根目录解析，并且必须留在项目的运行缓存内。缺失、损坏、不支持或过大的图像会绘制一个带红色 X 的不透明黑框，并报告一个错误而不停止脚本。解码在后台进行：绘制尚未就绪的图像是透明的，图像会在脚本下次绘制它时出现。默认印记略有半透明，并有一像素的 alpha 溢出，因此下方的蜡笔笔触仍隐约可见；`stamp` 可以覆盖它。

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — 扁平的 `.crayon` 和 Lua 全局函数。`w` 或 `h` 可以为 `nil`：一个 `nil` 保持宽高比，两个 `nil` 使用自然大小。
- `image.load(path)` — 返回整数句柄，按解析后的路径去重。永不阻塞；错误路径会成为 `"error"` 条目。
- `image.status(id_or_path)` — 返回 `"loading"`、`"ready"` 或 `"error"`。
- `image.size(id)` — 返回自然宽度和高度，或在就绪前返回 `nil, nil`。
- `image.draw(id, x, y, opts?)` — 选项：`w`、`h`、`sx`、`sy`、`sw`、`sh`、`rotation`（度数，顺时针）、`ox`/`oy`（归一化轴心，默认 0.5）、`flip_x`、`flip_y`、`alpha`（0..1）、`tint`（乘以 RGB）和 `stamp`（0..1）。
- `image.draw_rect(id, x, y, w, h)` — 显式目标矩形。
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — 源子矩形；目标默认使用源大小。
- `image.unload(id)` 和 `image.clear_cache()` — 释放已解码的数据。已经印到当前页面上的像素会保留，直到页面被清除或脚本重新绘制。
- 图像 API 不适用于独立脚本和 API 版本 1 的项目。

## 画笔

- `pen(color)` 或 `pen(color, radius)` — 设置颜色（以及可选宽度 1..24）。
- `thickness(n)` — 设置画笔半径。
- 颜色：在任何接受颜色的地方——`pen`、所有图画和填充命令、`clear` 以及 `drawtext`——都可以使用任何 X11 颜色名称，例如 `red`、`skyblue`、`light goldenrod yellow`、`gray42`，或十六进制表示法 `#f00` / `#FF0000`（3 位或 6 位数字，不区分大小写）。查找不区分大小写，并忽略空格、连字符和下划线。完整表格位于 `assets/x11-colors.txt`（唯一事实来源）；设置 `CRAYON_COLORS=/path/to/file` 可使用相同 `R G B name` 形式的其他表格。在 `.crayon` 文件中，多词名称要加引号：`pen "light goldenrod yellow"`。未知名称和格式错误的十六进制值会引发 Lua 错误，并附上脚本位置和简短提示。

## 文本

文本使用嵌入式 **Noto Sans Mono** 可变字体处理拉丁文、希腊文和西里尔文；使用嵌入式 **Noto Sans SC/JP/KR** 字体作为 CJK 回退；并使用嵌入式 **Noto Color Emoji** 字体处理表情符号。坐标是行框的左上角（与 `rectangle` 相同），终端光标从 `(16, 16)` 开始。单次文本调用最多接受 10,000 个字符；更长的字符串会引发错误，而不是阻塞事件循环。

中文、日文和韩文文本按字符选择字体：汉字使用 Noto Sans SC（繁体中文码点也会以 SC 风格字形渲染），假名使用 Noto Sans JP，谚文使用 Noto Sans KR。如果 SC 缺少某个汉字字形，会依次尝试 JP 和 KR。`weight` 通过可变 `wght` 轴应用于 CJK；`width` 对 CJK 没有效果，因为这些字体没有宽度轴。CJK 的前进宽度是全角（谚文略窄），`text.measure` 报告实际的整形宽度。默认可忽略的码点（变体选择符、ZWJ、IVS U+E0100–E01EF、零宽连接符/空格、标签）不绘制任何内容，也不占空间，除非它们是彩色表情符号序列的一部分。编辑器和 UI 窗口使用相同的回退。行高仍来自 Noto Sans Mono，因此混合行会保持编辑器统一的网格行距。

表情符号使用自己的调色板绘制，因此 `color` 只应用于单色字形和下划线。`size` 适用于表情符号；`weight` 和 `width` 不适用（表情字体是静态的），而 `italic` 会添加与单色文本相同的合成倾斜。表情符号序列会作为一个整体整形：ZWJ 家庭、旗帜、键帽（`1️⃣`）和肤色都保持单一前进宽度，`text.measure` 会报告该整形宽度。具有文本形式的字符会保持单色，除非它请求彩色呈现，因此 `©` 是文本，而 `©️`（带 U+FE0F）是彩色。编辑器背面也会渲染彩色表情符号；其光标、选区、查找高亮和鼠标位置都遵循整形后的簇宽度。

- `drawtext(text, attributes?, color?)` — 终端风格打印：在光标处绘制并移动到下一行（类似 `println`）。默认为当前画笔颜色。使用两个参数时，表或可识别的样式关键字会被视为属性；其他任何内容都会被当作颜色。
- `text.print(text, opts?)` — 在光标处绘制并水平前进。内嵌换行符会前进到下一行。
- `text.println(text?, opts?)` — 打印（默认为 `""`），然后在当前左边距处移动到下一行。
- `text.draw(text, x, y, opts?)` — 在显式坐标处绘制，不移动光标。换行符会向下前进。
- `text.at(x, y)` — 移动光标，并为后续行设置左边距。
- `text.newline(n?)` — 向下移动 `n` 行（默认 `1`），并回到边距处。
- `text.pos()` — 返回光标的 `x, y`。
- `text.attributes(opts)` — 合并持久默认值，包括 `color`。
- `text.reset()` — 恢复默认属性/颜色并重置光标。
- `text.measure(text, opts?)` — 以像素返回 `width, height`。

选项表：

```lua
{
  size = 18,             -- 6..256 pixels
  weight = 400,          -- variable 'wght' axis, 100..900
  width = 100,           -- variable 'wdth' axis, 62.5..100
  italic = false,        -- synthetic oblique
  underline = false,
  line_height = 1.25,    -- 0.5..4.0
  letter_spacing = 0,    -- -10..50 pixels
  color = "red",         -- optional persistent/explicit override
}
```

样式关键字字符串：`bold`、`italic`、`thin`、`light`、`regular`/`normal`、`medium`、`semibold`、`heavy`、`black`（字重 900）、`condensed`、`expanded`、`underline`。多个关键字可以组合在一个字符串中，例如 `"bold italic"`。由于 `black` 是样式关键字，因此在原本会有歧义的双参数 `drawtext` 中想表示颜色时，请写 `#000000`。黑色字重的本地化别名（法语 `noir`、西班牙语 `negra`、意大利语 `nerissimo`、德语 `schwarz`、俄语 `чёрный`、荷兰语 `zwart`、葡萄牙语 `preto`、挪威语和瑞典语 `svart`、丹麦语 `sort`、芬兰语 `musta`）遵循同样的规则。

颜色优先级：选项表中的 `color`，然后是显式位置颜色，然后是持久的 `text.attributes{ color = ... }`，最后是当前画笔颜色。

`clear()` 会将光标重置到边距，但保留文本属性；`canvas.reset()` 和 `text.reset()` 会恢复默认值。

## 页面（翻页动画）

- `flipon(fps)` — 启用双缓冲翻页动画模式。
- `flip()` — 交换缓冲区并让出执行，直到下一帧。
- `flipoff()` — 禁用翻页动画模式。

一次进入 Lua（一帧，或一次菜单回调）最多可以运行 2 秒。运行时间更长且不让出执行的脚本——例如从不调用 `flip()` 的循环——会在卡住的那一行被停止并报错。动画脚本不受影响，因为 `flip()` 会结束该次进入，下一帧会获得新的预算。

## 时间与计时器（API 版本 2）

- `time()` — 本次运行开始以来的活动运行秒数。窗口暂停或失去焦点时（除非启用了后台窗口），时钟会停止，因此暂停后不会突然跳变。
- `wait(seconds)` — 让正在运行的脚本暂停指定秒数的活动时间。`wait(0)` 在下一轮恢复。只有正在运行的脚本可以等待；菜单和计时器回调不能。
- `timers.after(delay, fn)` — 在 `delay` 个活动秒后执行一次 `fn`。返回计时器 id。
- `timers.every(interval, fn[, options])` — 每隔 `interval` 个活动秒执行 `fn`。返回 id。`options.immediate` 立即触发；`options.count` 在执行指定次数后停止。
- `timers.pause(id)`、`timers.resume(id)`、`timers.cancel(id)` — 控制计时器；当 id 仍然有效时返回 `true`。
- `timers.remaining(id)` — 距离下次触发的活动秒数，或 `nil`。
- `timers.clear()` — 取消所有计时器。

计时器回调在帧之间于主 Lua 状态上运行，和菜单回调一样：它们可以绘制并修改计时器，但不能调用 `wait()`。暂停的项目不会突发触发迟到的回调。`timers.*` 仅适用于 Lua，因为 `.crayon` 没有对象语法。

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## 画布

- `canvas.speed(n)` — 节奏 0..10（0 为即时，默认 6）。
- `canvas.reset(w, h)` — 调整/清除所有页面。每个维度必须在 `1..4096` 范围内；更大的值会引发错误，而不是分配无界画布。
- `canvas.w()`、`canvas.h()` — 当前尺寸。

## 输入

- `key(name)` — 按住时为 true。
- `keydown(name)` — 按下的那一步为 true。
- `keyup(name)` — 松开的那一步为 true。
- `mouse()` — 返回画布坐标中的 `x, y`。
- `mouse.window()` — 返回窗口像素中的 `x, y`。
- `mousedown(btn)` — 按住时为 true（`left`、`right`、`middle`）。
- `mouseclick(btn)` — 点击的那一步为 true。
- `cursor(name)` — 在图画一侧设置鼠标指针（`default`、`pointer`、`text`、`crosshair`、`move`、`wait`、`progress`、`help`、`notallowed`、`grab`、`grabbing`、`ewresize`、`nsresize`、`neswresize`、`nwseresize`、`colresize`、`rowresize`、`allresize`、`none`）。`cursor()` 恢复 `default`；`none` 隐藏指针。**需要 API version 2。** 编辑器一侧始终显示可见的文本光标。

按键名称：`a`..`z`、`0`..`9`、`left`、`right`、`up`、`down`、`space`、`enter`、`tab`、`shift`、`ctrl`、`alt`、`backspace`。ESC 保留用于翻页，不会传递给脚本。

## 窗口与屏幕

- `window.width()`、`window.height()` — 客户端区域，以**物理像素**为单位。
- `window.scale()` — DPI 缩放因子（例如 Retina 显示器上的 `2.0`）。
- `window.focused()` — 图画窗口拥有键盘焦点时为 true。
- `screen.width()`、`screen.height()` — 主显示器尺寸，以**逻辑点**为单位。
- `canvas.w()`、`canvas.h()` — 画布分辨率，以像素为单位；这可能不同于窗口尺寸，因为画布会被缩放以适应。

## 设置

每个脚本都会在 `~/Library/Application Support/Crayon/settings/<hash>.toml` 获得一个持久 TOML 文件，其中哈希由规范化后的脚本路径派生。无标题/编辑器脚本使用 `<console>` 上下文。移动或重命名脚本会开始一个新的设置文件。

- `setting()` — 返回顶层键的排序数组。
- `setting(key)` — 返回值；键不存在时返回 `nil`。
- `setting(key, value)` — 存储值；传入 `nil` 会移除该键。

值可以是布尔值、有限数字、字符串和嵌套表（映射或 1..n 数组）。函数、userdata、线程、循环引用的表以及 NaN/Infinity 会被拒绝并报错。

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` 是扁平全局函数，因此在 `.crayon` 中也可以使用：

```crayon
setting volume 0.7
volume = setting("volume")
```

设置文件是用户可编辑的 TOML。格式错误的文件会在启动时报告，脚本会以空设置开始；随后写入设置会以规范化的 TOML 形式重写该文件（注释不会被保留）。

### 应用偏好设置（macOS）

**Crayon > 设置…**（Cmd+,）会打开一个原生面板，每次更改都会保存，没有“确定/取消”按钮。偏好设置是应用范围的（不是每个脚本单独设置），位于 `~/Library/Application Support/Crayon/preferences.toml`：

- **纸张** 选择默认纹理。在内部和命令行中，浅色默认值仍为 `subtle`；**羊皮纸** 是 `parchment`，**纯白** 是 `none`。显式的 `--paper` 标志只会在该次启动中覆盖已保存的值。
- **手柄** 选择 **任意手柄**（第一个连接的手柄）或特定型号。如果不可用，Crayon 会使用第一个连接的手柄。
- **音频输出** 选择系统默认设备或指定设备。缺少的设备会回退到默认设备并给出消息；如果音乐正在播放，会在新设备上重新开始。
- **编辑器文字大小** 缩放每个编辑器（小、中、大）。
- **失去焦点时继续运行** 让所有窗口在 Crayon 是活动应用时继续运行。关闭它时，只有获得焦点的窗口会运行，未获得焦点的音频会停止。
- **音乐** 和 **音效** 是主音量（0–100%），会与每个脚本自己的 `music.volume`/`sound` 音量相乘。

更改会立即应用于每个打开的窗口，新窗口会继承这些设置。

## 语言

- `language()` — 以小写字符串返回当前 UI 语言代码（`"en"`、`"fr"`、`"de"`、…）。它遵循在设置中选择的语言或 `--locale` 指定的语言，而不是操作系统的区域设置或项目清单中的词汇；在 `.crayon` 脚本中，该命令使用该脚本的本地化名称。**需要 API version 2。** 在版本 1 中，`language` 不会被暴露，仍作为普通标识符。

## 菜单（仅 Lua）

`menu` 构建原生菜单。脚本菜单位于页面的 **runner** 一侧：编辑器菜单栏显示“文件”和“帮助”，翻到图画一侧时，它们会被脚本的菜单替换（Crayon 应用菜单仍然可用）。翻回编辑器会恢复“文件”和“帮助”。

它有意 **不** 属于 `.crayon`：该语言没有对象或成员访问。菜单属于正在运行的脚本；在 macOS 上，标准应用菜单（关于/隐藏/退出，包括 Cmd+Q）会与脚本菜单一起保留。菜单栏会在第一次调用 `menu.add` 时延迟创建，因此从不使用该 API 的脚本会保留平台默认菜单。

构造函数返回整数 **句柄**。将这些句柄传回去以更改或移除条目。

- `menu.add(title)` — 追加一个顶层菜单；返回一个句柄。
- `menu.add(title, items)` — 同上，然后追加 `items` 数组中的每个条目。
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — 在菜单句柄下追加一个嵌套菜单。
- `menu.item(parent, label, opts?)` — 向菜单句柄追加一个条目。
- `menu.separator(parent)` — 追加一个分隔线。
- `menu.remove(handle)` — 移除一个条目。移除菜单也会移除其所有后代，并丢弃它们的 Lua 回调。
- `menu.clear()` — 移除所有由脚本创建的菜单和条目。
- `menu.set_enabled(handle, enabled)` — 启用或禁用菜单/条目。
- `menu.set_checked(handle, checked)` — 设置复选条目的状态。
- `menu.set_label(handle, text)` — 更改菜单或条目的标签。

`menu.item` 的 `opts` 表：

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

`items` 数组可以包含：

- 字符串：条目标签（`"-"` 或 `"---"` 会添加分隔线），
- 带有 `label`（或 `text`，或 `[1]`）以及任意 `opts` 字段的表，
- 带有 `separator = true` 的表。

复选条目在被点击时会原生切换；回调可以调用 `menu.set_checked(handle, value)` 来显式存储状态：

```lua
local tools = menu.add("Tools")
local grid = false
local grid_item
grid_item = menu.item(tools, "Show grid", {
  checked = grid,
  on_click = function()
    grid = not grid
    menu.set_checked(grid_item, grid)
  end,
})
menu.separator(tools)
menu.item(tools, "Clear", { on_click = function() clear() end })
```

加速键使用 `muda` 的语法：先写修饰键，再写一个按键，例如 `Ctrl+S`、`Shift+Alt+K`、`CmdOrCtrl+Q`（`CmdOrCtrl` 在 macOS 上是 Command，在其他平台上是 Control）。无效语法会引发 Lua 错误。加速键激活在 macOS 上是原生的；在 Windows 上，它取决于应用消息循环对加速键的转换，而 winit 目前不会执行该转换，因此在那里请将该字符串视为显示的快捷键提示。

回调从主循环运行，不在渲染期间，也不在原生菜单跟踪期间，因此它们可以绘制、更改画布，或添加/移除菜单（包括它们自己的条目）。`canvas.reset(w, h)` 也会调用 `menu.clear()`，因为它会开始一个新场景。

在 Linux/BSD 上，Crayon 构建的 `muda` 不包含 GTK；菜单调用会被接受，但没有可见效果。

## 文件路径

有五个调用接受文件路径：`savepng(path)`、`music.load(path)`、`sound.load(path)`、`playmusic(path)`，以及 `playsound(id or path)` 的路径形式。绝对路径会完全按书写使用。相对路径会相对于正在运行的脚本所在目录——即包含脚本文件的文件夹——解析，而不是相对于 Crayon 的当前工作目录。拼接是词法层面的：Crayon 不会展开 `~`、规范化 `..`、检查文件是否存在，也不会将访问限制在沙盒内。

只要脚本有文件，脚本目录就存在：在命令行传入的文件、从 Finder 或 `open` 打开的文件，或在编辑器中打开或保存的文件。Crayon 会在可能时规范化脚本路径（否则回退到书写时的路径），因此符号链接的脚本会从真实文件所在文件夹解析。新文档已经在 `~/Documents/Crayon` 中有一个路径。无标题文档（仅在文件创建失败时）和管道标准输入没有脚本文件，因此相对路径保持原样，由操作系统相对于进程工作目录解析，而进程工作目录取决于 Crayon 的启动方式（Finder 或 Dock 启动通常使用 `/`）。另存为会为无标题缓冲区提供路径，因此之后的运行会在保存文件旁边解析。位于 `~/Library/Application Support/Crayon/settings/<hash>.toml` 的每个脚本设置文件与路径解析无关，并且保持不变。App Store 构建在 macOS App Sandbox 中运行。新脚本及其同级资源位于应用的 `Documents/Crayon` 文件夹（`~/Documents/Crayon`，或在 App Sandbox 中为容器的 Documents 文件夹）；Crayon 自己的数据位于 `~/Library/Application Support/Crayon`。打开和保存使用系统文件面板，通过用户选择的读/写授权，授予你所选文件的访问权限。从容器外部打开的脚本可以读取该文件，但不能读取它旁边的模块或资源，因为选择文件只会授予该文件。Crayon 第一次运行此类脚本时，会请求访问脚本文件夹的权限，并将该选择记住为安全范围书签，因此 `require`、`dofile` 和相对资源路径在之后的启动中可用；取消请求会使那些文件在该次启动中不可读。捆绑的游戏和教程位于应用包中，其所有资源都可用。在 Windows 上，应用数据文件夹是 `%APPDATA%\Crayon`；在 Linux 上它是 `$XDG_DATA_HOME/crayon`（或 `~/.local/share/crayon`）。

`.crayon` 脚本没有 `io`、`os`、`package`、`load`、`loadfile`、`dofile` 或 `require`；`savepng`、`playmusic` 和 `playsound` 是它们唯一的文件系统访问方式，并且遵循上面的规则。`.lua` 脚本会获得真正的全局量。`dofile` 和 `loadfile` 被包装为像上面五个调用那样解析相对名称。`package.path` 会加上前缀 `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`，因此 `require` 会先在脚本旁边查找，然后回退到相对于 CWD 的 `./?.lua` 和系统路径；`package.cpath` 不受影响。其他核心函数——`io.open`、`io.lines`、`os.remove`、`os.rename` 以及 `io` 和 `os` 的其余部分——不会被调整，仍相对于进程工作目录。

例如，在 `/Users/me/art/game.lua` 中调用 `music.load("sounds/theme.mid")` 会打开 `/Users/me/art/sounds/theme.mid`；从无标题缓冲区或管道标准输入进行同样的调用，会相对于进程工作目录打开 `sounds/theme.mid`。当结果不能取决于脚本的启动方式时，请使用绝对路径。

## 音乐（通过 SoundFont 播放 MIDI）

- `music.load(path)` — 加载 `.mid` 歌曲。相对路径相对于脚本旁边解析；参见“文件路径”一节。
- `music.play()` — 开始播放。
- `music.pause()` — 暂停播放。
- `music.stop()` — 停止播放。
- `music.loop(enabled)` — 切换循环。
- `music.tempo(n)` — 设置速度倍数。
- `music.volume(v)` — 将音量设置为 `0` 到 `2`（默认 `0.7`）；超出该范围的值会被限制。设置中的音乐主音量会缩放结果。
- `music.playing()` — 正在播放时为 true。

当窗口失去焦点（关闭“失去焦点时继续运行”时）或 Crayon 被停用时，音乐会自动暂停，并在焦点返回时从同一位置继续。显式的 `music.pause()` 会保持暂停。关闭该偏好设置时，在两个文档窗口之间移动焦点仍会停止前一个窗口的音频，而不是继续它；每当音乐以这种方式暂停时，音效也会停止。如果无法打开音频输出设备，`music.load` 和 `music.play` 仍会静默成功；此时 `music.playing()` 会保持 false。

## 声音（采样与声部）

- `sound.load(path)` — 加载声音；返回一个 id。相对路径相对于脚本旁边解析；参见“文件路径”一节。
- `sound.play(id, opts?)` — 播放一次。`opts`：`{ volume, pitch }`。
- `sound.start(id, opts?)` — 启动一个声部；返回声部 id。`opts`：`{ volume, pitch, loop }`。
- `sound.pitch(voice_id, pitch)` — 调整正在运行的声部的音高比例。
- `sound.volume(voice_id, vol)` — 调整正在运行的声部的音量。
- `sound.stop(voice_id?)` — 停止一个声部，如果省略则停止所有声部。

## 便捷函数（适合儿童）

- `playmusic(path)` — 加载并播放音乐文件。相对路径相对于脚本旁边解析；参见“文件路径”一节。
- `playsound(id or path)` — 播放声音 id，或加载并播放文件。给定路径时，相对路径相对于脚本旁边解析；参见“文件路径”一节。
- `playnote(note, duration?, volume?, attack?, release?)` — 播放一个音符（数字 Hz 或像 "C4" 这样的名称）；时长默认为 0.3 秒，音量为 `0` 到 `1`，默认为 `1.0`。API 版本 2 添加可选的 `attack` 和 `release` 包络时间（秒）：音符在 `attack` 时间内渐入，在最后 `release` 秒内渐出，中间保持满音量。`attack` 默认为 0.01 秒，`release` 默认为音符的剩余时间。在版本 1 中传入其中任何一个都是错误。

## 手柄

- `gp(name)` — 按住时为 true。按键：`abutton`、`bbutton`、`xbutton`、`ybutton`、`cbutton`、`zbutton`、`start`、`select`、`mode`、`lt`、`lt2`、`rt`、`rt2`、`lthumb`、`rthumb`、`up`、`down`、`left`、`right`。
- `gpdown(name)` — 按下的那一步为 true。
- `gpup(name)` — 松开的那一步为 true。
- `gpaxis(name)` — 轴值，范围 -1..1。轴：`leftx`、`lefty`、`rightx`、`righty`、`lt`、`rt`。
- `gpconnected()` — 连接了手柄时为 true。

扳机可能根据控制器和平台以按键（`lt`/`rt`）或轴的形式到达；同时检查两者是可移植的选择。

## 输出

- `savepng(path)` — 将当前页面保存为 PNG。捕获正在主动绘制的缓冲区；在合成页面之后、`flip()` 之前调用。相对路径相对于脚本旁边解析；参见“文件路径”一节。
- `fps(n)` — 设置翻页动画帧率。
- `help(topic)` — 显示帮助。只打印扁平的 `.crayon` 主题；命令行启动会打印到终端，而窗口不显示正常输出。仅限 Lua 的主题（`menu`、`music`、`sound`、`window`、`text`、`reset`）会报告为错误。
