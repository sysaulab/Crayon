# Crayon API 레퍼런스

Crayon이 실행하는 스크립트에서 사용할 수 있는 Lua 전역입니다. 스크립트는 `.lua` 파일 또는 `.crayon` 파일일 수 있습니다(`CRAYONLANG.md` 참조). macOS에서는 이 레퍼런스를 **도움말 > Lua API 레퍼런스**에서도 볼 수 있습니다.

## 편집기와 페이지 넘기기

각 문서는 자체 창에 살고, 각 창은 종이 한 장입니다. 앞면은 그림이고, 뒷면은 그 창의 스크립트를 위한 편집기입니다. ESC는 페이지를 세로 중심축을 기준으로 약간의 원근감을 주어 넘깁니다. ESC를 눌러 편집기를 떠나면 버퍼가 새 페이지에서 실행되므로, 결과를 앞면에서 보게 됩니다.

- 명령 줄에서 전달된 스크립트는 즉시 실행되며 그림 면을 위로 해서 시작합니다. 편집기에는 그 소스가 들어 있습니다.
- 스크립트가 없으면 Crayon은 편집기의 뒷면에 작은 시작 프로그램과 함께 창 하나를 엽니다.
- 새 Crayon, 새 Lua, 열기…, 그리고 Finder/`open` 문서는 각각 새 창을 엽니다. 이미 열려 있는 파일을 열면 대신 그 창에 포커스가 갑니다.
- 포커스된 창만 Lua를 실행하고, 애니메이션하고, 오디오를 재생하고, 커서를 깜박입니다. 포커스가 없는 창은 마지막 프레임에서 멈추고 오디오도 멈춥니다. 포커스를 받으면 다시 시작합니다. 스크립트가 만든 메뉴는 포커스된 창을 따릅니다. 설정의 **포커스가 없어도 계속 실행** 옵션을 켜면 대신 Crayon이 활성 앱인 동안 모든 창이 실행됩니다(입력과 메뉴는 여전히 포커스를 따릅니다).
- **Crayon > 설정…**(Cmd+,)은 네이티브 자동 저장 패널을 엽니다: 종이 질감, 게임패드, 오디오 출력, 편집기 텍스트 크기, 백그라운드 창 동작, 그리고 음악/효과음 마스터 볼륨. 변경 사항은 모든 열린 창에 즉시 적용되고 `~/Library/Application Support/Crayon/preferences.toml`에 유지됩니다. 기본 종이는 설정에서 **종이**로 표시되지만 `subtle`로 저장됩니다. `--paper`는 한 번의 실행에 한해 저장된 선택을 덮어씁니다.
- 각 창에는 자체 편집기(줄 번호, 구문 색상, 선택, 실행 취소/다시 실행, 커서)와 설정이 있습니다. 편집기는 한 번에 하나의 파일만 작성합니다. 탭은 없습니다. **새 Crayon**과 **새 Lua**는 편집기가 열리기 전에 `~/Documents/Crayon`에 고유한 이름의 파일(`untitled.crayon`, `untitled-2.crayon`, …)을 만들어서, 새 문서에는 이미 경로가 있습니다. 문서 없이 실행하면 Crayon은 새로 만들기/열기/설정, **Finder에서 열기**(사용자 스크립트 폴더를 엽니다. Windows와 Linux에서는 **폴더 열기**로 표시됨), 그리고 두 개의 열인 **내 스크립트**(`Documents/Crayon`)와 **포함됨**(번들 게임, 튜토리얼, Lua API 레퍼런스)이 있는 크기 조절 가능한 환영 창을 보여 줍니다. macOS에서는 쓰기 가능한 사용자 스크립트 행에 시스템 공유 시트를 여는 공유 아이콘도 있습니다. 포함된 스크립트는 읽기 전용입니다. 하나를 편집하면 편집기가 복사본으로 전환되기 전에 스크립트와 그 `<name>.*` 자산을 `Documents/Crayon`으로 복사합니다.
- 저장/다른 이름으로 저장은 포커스된 창을 대상으로 합니다. 공유…(macOS)는 쓰기 가능한 사용자 스크립트에 대해 시스템 공유 시트를 열며, 버퍼가 수정된 경우 먼저 저장하도록 요청합니다. 이름 바꾸기…는 파일 이름이 선택된 도킹된 프롬프트를 엽니다(Enter로 이름 바꾸기, Esc로 취소). `.crayon`↔`.lua` 변경은 편집기 언어를 전환합니다. 삭제…는 확인 후 스크립트, 해당 스크립트별 설정, `<script>.*` 자산을 제거한 뒤 창을 닫습니다.  이 명령은 `Documents/Crayon`의 쓰기 가능한 스크립트에만 적용되며 그렇지 않으면 비활성화됩니다. 이름 바꾸기는 형제 자산(`<script>.mid`, `<script>.gui.lua`, …)을 제자리에 둡니다. 창 닫기는 해당 창의 편집 내용을 저장하도록 제안한 뒤 닫습니다. macOS에서는 앱이 창 없이 계속 실행됩니다(Dock/새로 만들기/열기가 하나를 다시 엽니다). 다른 플랫폼은 마지막 창과 함께 종료됩니다. 종료는 수정된 모든 창에 대해 확인을 요청하고 취소하면 중단합니다.
- 실행이 실패하면 해당 창은 편집기로 다시 넘어가고 문제가 된 소스 줄이 색칠되며, 설명이 그 줄 바로 아래의 전체 크기 패널에 나타납니다. 소스 줄이 없는 오류는 하단에 도킹된 패널에 나타납니다. 컴파일 오류는 빈 그림으로 넘어가지 않고 편집기에 머무르게 합니다.
- ESC는 넘기기용으로 예약되어 있으며 스크립트의 `key("escape")`로 전달되지 않습니다.

`print`와 유효한 `help` 출력은 창 편집기에 표시되지 않습니다. 명령 줄 실행에서만 터미널에 인쇄됩니다. 소스 줄이 있는 오류는 그 줄 아래에 나타나고, 다른 모든 오류는 하단 패널에 나타납니다. `help`는 평면 `.crayon` 레퍼런스를 기록합니다. `menu`, `music`, `text.*`, `window` 같은 Lua 전용 테이블 주제는 오류로 보고됩니다.

편집기의 **삽입** 메뉴는 색상 선택기와 검색 가능한 X11 색상 팔레트(둘 다 macOS 전용)는 물론, **그래픽**(그리기), **사운드**(재생 명령), **애니메이션**(플립북 명령), **기타**(설정, 파일, 입력, Lua 전용 `text.*`/`canvas.*` 도우미)로 묶인 언어 구문과 평면 API 스니펫을 제공합니다. 스니펫은 문서의 언어와 스크립트 어휘를 따르고, 선택 영역을 대체하며, 한 단계로 실행 취소됩니다.

## 매뉴얼

macOS에서 **도움말 > Crayon 매뉴얼**은 자체 창에 스크롤 가능한 Markdown 가이드를 엽니다. 프로그래밍을 소개하고, 표와 예제로 `.crayon` 언어를 설명하며, 애니메이션 집과 가족 장면을 만듭니다. 매뉴얼 창은 Cmd+W로 닫을 수 있고, 문서 창은 열린 채로 남습니다.

## API 버전 관리와 현지화


버전 1은 현재 이름(`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`)과 이름이 있는 게임패드 면 버튼(`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`)을 사용합니다. 예전 밑줄 표기와 단일 문자 버튼 이름은 별칭이 아닙니다. 문서화된 `plot`/`rect`/`fullrect` 별칭은 v1의 일부로 남습니다. 버전 2는 `language()`와 `cursor()` 호출, `ellipse`/`fullellipse` 명령(영어 전용 `oval`/`fulloval` 별칭 포함), `playnote`의 `attack`/`release` 엔벨로프 인수, 그리고 이미지 API를 추가합니다. 버전 1에서는 이 이름들이 예약되지 않으며 일반 식별자로 사용할 수 있습니다.

호스트된 프로젝트는 `manifest.toml`의 `[localization.language]` 테이블에서 하나의 어휘를 선언할 수 있습니다. 표준 단어 -> 현지화된 단어 형식입니다. 이 별칭은 프로젝트의 모든 스크립트에 적용되고 변수 이름에서 예약되며 해당 개념의 영어 표준어를 대체합니다. 매니페스트의 `locale` 필드는 메타데이터일 뿐입니다. 내장 로캘 파일은 앱 UI의 번역이며 편집기가 어휘를 제안할 때 사용하는 소스입니다. 색상, 음 이름, 커서 이름은 표준 영어로 유지됩니다. 평면 `.crayon` 도움말과 API 오류는 프로젝트 어휘를 따릅니다.

프로젝트의 `.lua` 스크립트는 매니페스트의 API 버전을 사용하지만 코드 단어는 영어 전용으로 유지됩니다. 실제 전역을 유지하며, 제거된 API 이름을 보고하고 버전으로 제한된 호출(예: 버전 2 이전의 `language()` 또는 `image`)을 보류하는 버전 인식 프록시로 감쌉니다.

내장 UI 로캘은 `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja`, `ko`입니다. 현지화된 `.crayon` 스크립트는 여전히 표준 Lua를 내보내므로 API 테이블과 Lua 동작은 바뀌지 않습니다.

`.crayon` 변수 이름은 비ASCII 문자를 사용할 수 있습니다(예: 키릴 문자 `счёт`). 트랜스파일러는 이를 안정적인 내부 `_cz_…` 이름으로 바꾸고 오류 메시지에서 원래 표기를 복원합니다. ASCII 이름과 `.lua` 스크립트는 변경되지 않습니다.

앱 UI 언어는 macOS 시스템 언어를 따르며 설정(**언어**)에서 선택하거나 `--locale fr`로 한 번의 실행에 한해 덮어쓸 수 있습니다. 새 프로젝트는 앱 언어를 사용해 현지화된 시작 프로그램과 이에 맞는 매니페스트 별칭을 생성합니다. 로캘 파일은 내장되어 있으며 `~/Library/Application Support/Crayon/locales/*.toml`에서 확장하거나 덮어쓸 수 있습니다. [LOCALIZATION.md](LOCALIZATION.md)를 참조하십시오.

## 오류

API 실수는 스크립트 줄, 함수, 인수, 그리고 기대한 내용과 함께 보고됩니다:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

옵션은 엄격합니다: 불리언은 `true` 또는 `false`를 요구하고, 숫자는 숫자를 요구하며, 알 수 없는 옵션 이름이나 값은 조용히 무시되지 않고 보고됩니다.

## 그림

그리기 좌표와 반지름은 유한해야 하며 ±1e9 이내여야 합니다. 선분과 채워진 도형은 캔버스에 맞게 잘리므로 매우 큰 값도 앱을 막을 수 없고, 단지 보이는 부분만 그립니다.

`color`가 선택 사항인 경우 항상 모든 색상 이름이나 16진수 값을 받아들이며 기본값은 활성 펜 색상입니다. `clear()`는 예외로, 색상이 주어지지 않으면 흰색으로 지웁니다.

- `line(x1, y1, x2, y2[, color])` — 현재 펜으로 직선.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — 호. 0°는 오른쪽, 90°는 아래입니다.
- `circle(cx, cy, r[, color])` — 원 윤곽.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — 타원 윤곽, 가로 반지름 `rx`, 세로 반지름 `ry`. `oval`은 영어 전용 별칭입니다(API 버전 2).
- `rectangle(x, y, w, h[, color])` — 사각형 윤곽.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — 점들을 지나는 닫힌 다각형 윤곽. 연속된 점이 연결되고 마지막 점이 첫 점으로 이어집니다. 최소 3개의 `(x, y)` 쌍과 짝수 개의 인수가 필요합니다.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — 짝수-홀수 규칙을 사용하는 채워진 다각형. 희미한 크레용 브러시가 아니라 단색 범위(예: `fullrectangle`처럼)를 채우므로 큰 도형도 불투명하고 저렴하게 유지됩니다. 최소 3개의 `(x, y)` 쌍이 필요합니다.
- `fullrectangle(x, y, w, h[, color])` — 단색 사각형.
- `fullcircle(cx, cy, r[, color])` — 채워진 원.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — 채워진 타원, 가로 반지름 `rx`, 세로 반지름 `ry`. `fulloval`은 영어 전용 별칭입니다(API 버전 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — 채워진 부채꼴.
- `dot(x, y, color?)` — 표준 크레용 불투명도(85%)의 단색 점 하나, 현재 펜 너비 사용.
- `plot(x, y, color?)` — `dot`의 별칭(호환성을 위해 유지).
- `blot(x, y[, color])` — 현재 펜으로 희미한 브러시 자국 하나. 반복해 자신만의 질감 있는 획을 만들 수 있습니다. `line`, `circle`, `arc`, `ellipse`는 이러한 자국들의 연속으로 만들어집니다. (이것이 `plot`의 예전 동작입니다.)
- `floodfill(x, y[, color])` — 인접 영역 채우기.
- `clear([color])` — 현재 페이지 지우기, 선택적으로 색상으로 채우기.

## 이미지 (API 버전 2, 호스트된 프로젝트 전용)

이미지는 `.crapp` 프로젝트 안의 로컬 파일입니다. 그리기 호출 시점에 크레용 캔버스에 합성되므로 소스 순서대로 선, 채우기, 텍스트 사이에 끼어듭니다. 그런 다음 종이 텍스처가 페이지 전체에 곱해집니다. 지원 형식은 PNG, JPEG, GIF(첫 프레임), BMP, WebP입니다. 경로는 진입 파일이 있는 폴더, 그 다음 프로젝트 루트를 기준으로 해석되며 프로젝트의 실행 캐시 안에 있어야 합니다. 이미지가 없거나 손상되었거나 지원되지 않거나 너무 크면 빨간 X가 있는 불투명한 검은 상자를 그리고 스크립트를 멈추지 않은 채 오류 하나를 보고합니다. 디코딩은 백그라운드에서 이루어집니다. 아직 준비되지 않은 이미지를 그리면 투명하게 처리되며, 스크립트가 다음에 그 이미지를 그릴 때 나타납니다. 기본 스탬프는 약간 반투명하고 1픽셀 알파 번짐이 있어 아래의 크레용 작업이 희미하게 보입니다. `stamp`로 이를 덮어쓸 수 있습니다.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — 평면 `.crayon` 및 Lua 전역입니다. `w` 또는 `h`는 `nil`일 수 있으며, 하나가 `nil`이면 종횡비를 유지하고 둘 다 `nil`이면 자연 크기를 사용합니다.
- `image.load(path)` — 해석된 경로별로 중복 제거된 정수 핸들을 반환합니다. 절대 차단하지 않으며 잘못된 경로는 `"error"` 항목이 됩니다.
- `image.status(id_or_path)` — `"loading"`, `"ready"`, `"error"` 중 하나를 반환합니다.
- `image.size(id)` — 자연 너비와 높이를 반환하거나 준비될 때까지 `nil, nil`을 반환합니다.
- `image.draw(id, x, y, opts?)` — 옵션: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation`(도, 시계 방향), `ox`/`oy`(정규화된 피벗, 기본값 0.5), `flip_x`, `flip_y`, `alpha`(0..1), `tint`(RGB 곱하기), `stamp`(0..1).
- `image.draw_rect(id, x, y, w, h)` — 명시적 대상 사각형.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — 소스 하위 사각형이며 대상은 기본적으로 소스 크기를 사용합니다.
- `image.unload(id)` 및 `image.clear_cache()` — 디코딩된 데이터를 해제합니다. 현재 페이지에 이미 찍힌 픽셀은 페이지를 지우거나 스크립트가 다시 그릴 때까지 남습니다.
- 이미지 API는 독립 실행형 스크립트와 API 버전 1 프로젝트에서는 사용할 수 없습니다.

## 펜

- `pen(color)` 또는 `pen(color, radius)` — 색상(및 선택적 너비 1..24) 설정.
- `thickness(n)` — 브러시 반지름 설정.
- 색상: 색상이 허용되는 모든 곳 — `pen`, 모든 그리기 및 채우기 명령, `clear`, `drawtext` — 에서 X11 색상 이름(예: `red`, `skyblue`, `light goldenrod yellow`, `gray42`) 또는 16진수 표기 `#f00` / `#FF0000`(3자리 또는 6자리, 대소문자 무시)을 사용합니다. 조회는 대소문자를 무시하고 공백, 하이픈, 밑줄을 무시합니다. 전체 표는 `assets/x11-colors.txt`(단일 진실 원천)에 있습니다. 동일한 `R G B name` 형식의 대체 표를 사용하려면 `CRAYON_COLORS=/path/to/file`을 설정하십시오. `.crayon` 파일에서는 여러 단어 이름을 인용하십시오: `pen "light goldenrod yellow"`. 알 수 없는 이름과 잘못된 16진수는 스크립트 위치와 짧은 힌트를 담은 Lua 오류를 발생시킵니다.

## 텍스트

텍스트는 라틴, 그리스, 키릴 문자에 내장 **Noto Sans Mono** 가변 폰트를, CJK 대체로 내장 **Noto Sans SC/JP/KR** 폰트를, 이모지에 내장 **Noto Color Emoji** 폰트를 사용합니다. 좌표는 줄 상자의 왼쪽 위이며(`rectangle`처럼), 터미널 커서는 `(16, 16)`에서 시작합니다. 한 번의 텍스트 호출은 최대 10,000자까지 받습니다. 더 긴 문자열은 이벤트 루프를 막지 않고 오류를 발생시킵니다.

중국어, 일본어, 한국어 텍스트는 문자별로 선택됩니다: 한자는 Noto Sans SC를 사용하고(번체 중국어 코드 포인트도 SC 스타일 글리프로 렌더링됨), 가나는 Noto Sans JP, 한글은 Noto Sans KR을 사용합니다. SC에 한자 글리프가 없으면 JP, 그다음 KR을 시도합니다. `weight`는 가변 `wght` 축을 통해 CJK에 적용되며, `width`는 해당 폰트에 너비 축이 없으므로 CJK에 영향을 주지 않습니다. CJK 전진 폭은 전각이며(한글은 약간 더 좁음), `text.measure`는 실제 셰이핑된 너비를 보고합니다. 기본 무시 가능 코드 포인트(변형 선택자, ZWJ, IVS U+E0100–E01EF, 제로 폭 결합자/공백, 태그)는 컬러 이모지 시퀀스의 일부가 아닌 한 아무것도 그리지 않고 공간도 차지하지 않습니다. 편집기와 UI 창은 같은 대체 폰트를 사용합니다. 줄 높이는 여전히 Noto Sans Mono에서 오므로 혼합된 줄도 편집기의 균일한 행 그리드를 유지합니다.

이모지는 자체 팔레트로 그려지므로 `color`는 단색 글리프와 밑줄에만 적용됩니다. `size`는 이모지에 적용되고 `weight`와 `width`는 적용되지 않으며(이모지 폰트는 정적), `italic`은 단색 텍스트와 같은 합성 기울임을 추가합니다. 이모지 시퀀스는 하나의 단위로 셰이핑됩니다: ZWJ 가족, 국기, 키캡(`1️⃣`), 피부색은 단일 전진 폭을 유지하며 `text.measure`는 그 셰이핑된 너비를 보고합니다. 텍스트 형태가 있는 문자는 컬러 표시를 요청하지 않는 한 단색으로 유지되므로 `©`는 텍스트이고 `©️`(U+FE0F 포함)는 컬러입니다. 편집기 뒷면도 컬러 이모지를 렌더링합니다. 커서, 선택, 찾기 강조, 마우스 위치는 셰이핑된 클러스터 너비를 따릅니다.

- `drawtext(text, attributes?, color?)` — 터미널 스타일 인쇄: 커서에 그린 뒤 다음 줄로 이동합니다(`println`처럼). 기본값은 활성 펜 색상입니다. 인수가 두 개일 때 테이블이나 인식된 스타일 키워드는 속성으로, 그 밖의 것은 색상으로 취급합니다.
- `text.print(text, opts?)` — 커서에 그리며 가로로 전진합니다. 포함된 줄바꿈은 다음 줄로 전진합니다.
- `text.println(text?, opts?)` — 인쇄한 뒤(기본 `""`) 현재 왼쪽 여백에서 다음 줄로 이동합니다.
- `text.draw(text, x, y, opts?)` — 커서를 이동하지 않고 명시적 좌표에 그립니다. 줄바꿈은 아래로 전진합니다.
- `text.at(x, y)` — 커서를 이동하고 다음 줄들의 왼쪽 여백을 설정합니다.
- `text.newline(n?)` — `n`줄(기본 `1`) 아래로 이동하고 여백으로 돌아갑니다.
- `text.pos()` — 커서 `x, y`를 반환합니다.
- `text.attributes(opts)` — `color`를 포함한 지속 기본값을 병합합니다.
- `text.reset()` — 기본 속성/색상을 복원하고 커서를 재설정합니다.
- `text.measure(text, opts?)` — 픽셀 단위의 `width, height`를 반환합니다.

옵션 테이블:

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

스타일 키워드 문자열: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black`(굵기 900), `condensed`, `expanded`, `underline`. 여러 개를 하나의 문자열에 결합할 수 있습니다(예: `"bold italic"`). `black`이 스타일 키워드이므로, 그 밖에는 모호한 두 인수 `drawtext`에서 색상을 의미할 때는 `#000000`을 쓰십시오. 검정 굵기의 현지화 별칭(프랑스어 `noir`, 스페인어 `negra`, 이탈리아어 `nerissimo`, 독일어 `schwarz`, 러시아어 `чёрный`, 네덜란드어 `zwart`, 포르투갈어 `preto`, 노르웨이어와 스웨덴어 `svart`, 덴마크어 `sort`, 핀란드어 `musta`)도 같은 규칙을 따릅니다.

색상 우선순위: 옵션 테이블의 `color`, 그다음 명시적 위치 색상, 그다음 지속 `text.attributes{ color = ... }`, 그다음 활성 펜 색상.

`clear()`는 커서를 여백으로 재설정하지만 텍스트 속성은 유지합니다. `canvas.reset()`과 `text.reset()`은 기본값을 복원합니다.

## 페이지 (플립북)

- `flipon(fps)` — 이중 버퍼 플립북 모드를 활성화합니다.
- `flip()` — 버퍼를 교체하고 다음 프레임까지 양보합니다.
- `flipoff()` — 플립북 모드를 비활성화합니다.

Lua로의 한 번의 진입(한 프레임 또는 한 메뉴 콜백)은 최대 2초 동안 실행될 수 있습니다. 양보 없이 더 오래 실행되는 스크립트 — 예를 들어 `flip()`을 절대 호출하지 않는 루프 — 는 멈춘 줄에서 오류와 함께 중지됩니다. 애니메이션 스크립트는 `flip()`이 진입을 끝내고 다음 프레임이 새 예산을 받으므로 영향을 받지 않습니다.

## 시간과 타이머 (API 버전 2)

- `time()` — 이 실행이 시작된 이후의 활성 실행 시간(초)입니다. 창이 일시 중지되었거나 포커스가 없을 때(백그라운드 창이 켜져 있지 않은 경우) 시계가 멈추므로, 일시 중지 후에 갑자기 뛰지 않습니다.
- `wait(seconds)` — 실행 중인 스크립트를 지정한 활성 시간(초) 동안 멈춥니다. `wait(0)`은 다음 주기에 다시 시작합니다. 기다릴 수 있는 것은 실행 중인 스크립트뿐이며, 메뉴와 타이머 콜백은 기다릴 수 없습니다.
- `timers.after(delay, fn)` — `delay` 활성 초 후에 `fn`을 한 번 실행합니다. 타이머 id를 반환합니다.
- `timers.every(interval, fn[, options])` — `interval` 활성 초마다 `fn`을 실행합니다. id를 반환합니다. `options.immediate`는 즉시 실행하고, `options.count`는 지정한 횟수 후에 멈춥니다.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — 타이머를 제어합니다. id가 살아 있었으면 `true`를 반환합니다.
- `timers.remaining(id)` — 다음 실행까지의 활성 초, 또는 `nil`.
- `timers.clear()` — 모든 타이머를 취소합니다.

타이머 콜백은 메뉴 콜백처럼 프레임 사이에 메인 Lua 상태에서 실행됩니다. 그리기와 타이머 변경은 할 수 있지만 `wait()`는 호출할 수 없습니다. 일시 중지된 프로젝트는 늦은 콜백을 한꺼번에 실행하지 않습니다. `timers.*`는 Lua 전용입니다. `.crayon`에는 객체 문법이 없기 때문입니다.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## 캔버스

- `canvas.speed(n)` — 페이싱 0..10(0은 즉시, 기본값 6).
- `canvas.reset(w, h)` — 모든 페이지의 크기를 조정/지웁니다. 각 차원은 `1..4096`이어야 합니다. 더 큰 값은 무제한 캔버스를 할당하는 대신 오류를 발생시킵니다.
- `canvas.w()`, `canvas.h()` — 현재 크기.

## 입력

- `key(name)` — 누르고 있는 동안 true.
- `keydown(name)` — 눌린 단계에서 true.
- `keyup(name)` — 뗀 단계에서 true.
- `mouse()` — 캔버스 좌표의 `x, y`를 반환합니다.
- `mouse.window()` — 창 픽셀의 `x, y`를 반환합니다.
- `mousedown(btn)` — 누르고 있는 동안 true(`left`, `right`, `middle`).
- `mouseclick(btn)` — 클릭한 단계에서 true.
- `cursor(name)` — 그리기 쪽의 마우스 포인터를 설정합니다(`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()`는 `default`를 복원하고, `none`은 포인터를 숨깁니다. **API version 2가 필요합니다.** 편집기 쪽은 항상 보이는 텍스트 커서를 표시합니다.

키 이름: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC는 페이지 넘기기용으로 예약되어 있으며 스크립트에 전달되지 않습니다.

## 창과 화면

- `window.width()`, `window.height()` — **물리 픽셀** 단위의 클라이언트 영역.
- `window.scale()` — DPI 배율(예: Retina 디스플레이에서 `2.0`).
- `window.focused()` — 그림 창이 키보드 포커스를 가진 동안 true.
- `screen.width()`, `screen.height()` — **논리 포인트** 단위의 기본 모니터 크기.
- `canvas.w()`, `canvas.h()` — 픽셀 단위 캔버스 해상도. 캔버스가 맞게 조정되므로 창 크기와 다를 수 있습니다.

## 설정

각 스크립트는 `~/Library/Application Support/Crayon/settings/<hash>.toml`에 지속 TOML 파일을 받습니다. 해시는 정규화된 스크립트 경로에서 파생됩니다. 제목 없는/편집기 스크립트는 `<console>` 컨텍스트를 사용합니다. 스크립트를 이동하거나 이름을 바꾸면 새 설정 파일이 시작됩니다.

- `setting()` — 정렬된 최상위 키 배열을 반환합니다.
- `setting(key)` — 값을 반환하거나 키가 없으면 `nil`을 반환합니다.
- `setting(key, value)` — 값을 저장합니다. `nil`을 전달하면 키를 제거합니다.

값은 불리언, 유한 숫자, 문자열, 중첩 테이블(맵 또는 1..n 배열)일 수 있습니다. 함수, userdata, 스레드, 순환 테이블, NaN/Infinity는 오류와 함께 거부됩니다.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting`은 평면 전역 함수이므로 `.crayon`에서도 작동합니다:

```crayon
setting volume 0.7
volume = setting("volume")
```

설정 파일은 사용자가 편집할 수 있는 TOML입니다. 잘못된 파일은 시작 시 보고되고 스크립트는 빈 설정으로 시작합니다. 그런 다음 설정을 쓰면 파일이 정규화된 TOML 형식으로 다시 작성됩니다(주석은 보존되지 않음).

### 앱 환경설정 (macOS)

**Crayon > 설정…**(Cmd+,)은 변경할 때마다 저장하는 네이티브 패널 하나를 열며, 확인/취소 버튼이 없습니다. 환경설정은 앱 전역(스크립트별 아님)이며 `~/Library/Application Support/Crayon/preferences.toml`에 있습니다:

- **종이**는 기본 질감을 선택합니다. 내부적으로 그리고 명령 줄에서 밝은 기본값은 여전히 `subtle`입니다. **양피지**는 `parchment`이고 **순백**은 `none`입니다. 명시적 `--paper` 플래그는 해당 실행에 한해 저장된 값을 덮어씁니다.
- **게임패드**는 **모든 게임패드**(첫 번째 연결된 패드) 또는 특정 모델을 선택합니다. 사용할 수 없으면 Crayon은 첫 번째 연결된 패드를 사용합니다.
- **오디오 출력**은 시스템 기본값 또는 이름이 있는 장치를 선택합니다. 장치가 없으면 메시지와 함께 기본값으로 대체됩니다. 음악 재생은 새 장치에서 다시 시작됩니다.
- **편집기 텍스트 크기**는 모든 편집기의 크기를 조정합니다(작게, 보통, 크게).
- **포커스가 없어도 계속 실행**은 Crayon이 활성 앱인 동안 모든 창을 계속 실행합니다. 끄면 포커스된 창만 실행되고 포커스가 없는 창의 오디오는 멈춥니다.
- **음악**과 **효과음**은 각 스크립트 자체의 `music.volume`/`sound` 볼륨에 곱해지는 마스터 볼륨(0–100%)입니다.

변경 사항은 모든 열린 창에 즉시 적용되며 새 창은 이를 상속합니다.

## 언어

- `language()` — 활성 UI 로캘 코드를 소문자 문자열(`"en"`, `"fr"`, `"de"`, …)로 반환합니다. 설정에서 선택한 언어나 `--locale`을 따르며, 운영 체제 로캘이나 프로젝트 매니페스트의 어휘를 따르지 않습니다. `.crayon` 스크립트에서 이 명령은 해당 스크립트의 현지화된 이름을 사용합니다. **API version 2가 필요합니다.** 버전 1에서는 `language`가 노출되지 않고 일반 식별자로 남습니다.

## 메뉴 (Lua 전용)

`menu`는 네이티브 메뉴를 만듭니다. 스크립트 메뉴는 페이지의 **러너** 쪽에 있습니다: 편집기 메뉴 막대는 파일과 도움말을 보여 주고, 그림으로 넘기면 이를 스크립트의 메뉴로 대체합니다(Crayon 애플리케이션 메뉴는 계속 사용 가능). 편집기로 다시 넘기면 파일과 도움말이 복원됩니다.

이 API는 의도적으로 `.crayon`의 일부가 **아닙니다**: 그 언어에는 객체나 멤버 접근이 없습니다. 메뉴는 실행 중인 스크립트에 속합니다. macOS에서는 표준 애플리케이션 메뉴(정보/가리기/종료, Cmd+Q 포함)가 스크립트 메뉴와 함께 유지됩니다. 메뉴 막대는 첫 `menu.add`에서 지연 생성되므로 API를 사용하지 않는 스크립트는 플랫폼 기본값을 유지합니다.

생성자는 정수 **핸들**을 반환합니다. 항목을 변경하거나 제거하려면 그 핸들을 다시 전달하십시오.

- `menu.add(title)` — 최상위 메뉴를 추가하고 핸들을 반환합니다.
- `menu.add(title, items)` — 같지만 `items` 배열의 각 항목을 이어서 추가합니다.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — 메뉴 핸들 아래에 중첩 메뉴를 추가합니다.
- `menu.item(parent, label, opts?)` — 메뉴 핸들에 항목을 추가합니다.
- `menu.separator(parent)` — 구분선을 추가합니다.
- `menu.remove(handle)` — 항목 하나를 제거합니다. 메뉴를 제거하면 하위 항목도 제거되고 해당 Lua 콜백이 삭제됩니다.
- `menu.clear()` — 스크립트가 만든 모든 메뉴와 항목을 제거합니다.
- `menu.set_enabled(handle, enabled)` — 메뉴/항목을 활성화 또는 비활성화합니다.
- `menu.set_checked(handle, checked)` — 체크 항목의 상태를 설정합니다.
- `menu.set_label(handle, text)` — 메뉴나 항목 레이블을 변경합니다.

`menu.item`의 `opts` 테이블:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

`items` 배열에는 다음이 포함될 수 있습니다:

- 문자열: 항목 레이블(`"-"` 또는 `"---"`는 구분선 추가),
- `label`(또는 `text`, 또는 `[1]`)과 임의의 `opts` 필드가 있는 테이블,
- `separator = true`가 있는 테이블.

체크 항목은 클릭하면 네이티브로 토글됩니다. 콜백은 `menu.set_checked(handle, value)`를 호출해 상태를 명시적으로 저장할 수 있습니다:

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

액셀러레이터는 `muda`의 구문을 사용합니다: 수정자 먼저, 그다음 키 하나, 예를 들어 `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q`(`CmdOrCtrl`은 macOS에서 Command, 다른 곳에서는 Control). 잘못된 구문은 Lua 오류를 발생시킵니다. 액셀러레이터 활성화는 macOS에서 네이티브입니다. Windows에서는 애플리케이션 메시지 루프가 액셀러레이터를 변환하는지에 달려 있지만 winit은 현재 그렇게 하지 않으므로, 그곳의 문자열은 표시되는 단축키 힌트로 취급하십시오.

콜백은 렌더링 밖에서, 네이티브 메뉴 추적 밖에서 메인 루프에서 실행되므로 그림을 그리거나, 캔버스를 변경하거나, 메뉴(자기 항목 포함)를 추가/제거할 수 있습니다. `canvas.reset(w, h)`는 새 장면을 시작하므로 `menu.clear()`도 호출합니다.

Linux/BSD에서 Crayon은 GTK 없이 `muda`를 빌드합니다. 메뉴 호출은 허용되지만 보이는 효과가 없습니다.

## 파일 경로

다섯 개의 호출이 파일 경로를 받습니다: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)`, 그리고 `playsound(id or path)`의 경로 형식. 절대 경로는 적힌 그대로 사용됩니다. 상대 경로는 Crayon의 현재 작업 디렉터리가 아니라 실행 중인 스크립트의 디렉터리 — 스크립트 파일이 들어 있는 폴더 — 를 기준으로 확인됩니다. 결합은 어휘적입니다: Crayon은 `~`를 확장하지 않고, `..`를 정규화하지 않으며, 파일이 존재하는지 확인하지 않고, 샌드박스로 접근을 제한하지 않습니다.

스크립트 디렉터리는 스크립트에 파일이 있을 때마다 존재합니다: 명령 줄에서 전달되었거나, Finder나 `open`에서 열렸거나, 편집기에서 열거나 저장한 경우입니다. Crayon은 가능하면 스크립트 경로를 정규화하며(불가능하면 적힌 경로로 대체), 심볼릭 링크된 스크립트는 실제 파일의 폴더에서 확인됩니다. 새 문서에는 이미 `~/Documents/Crayon`에 경로가 있습니다. 제목 없는 문서(파일 생성이 실패한 경우에만)와 파이프된 stdin은 스크립트 파일이 없으므로 상대 경로는 적힌 그대로 남고 운영 체제가 프로세스 작업 디렉터리를 기준으로 확인합니다. 이는 Crayon이 어떻게 실행되었는지에 따라 달라집니다(Finder 또는 Dock 실행은 보통 `/`를 사용). 다른 이름으로 저장은 제목 없는 버퍼에 경로를 주므로 이후 실행은 저장된 파일 옆에서 확인됩니다. `~/Library/Application Support/Crayon/settings/<hash>.toml`의 스크립트별 설정 파일은 경로 확인과 무관하며 변경되지 않습니다. App Store 빌드는 macOS App Sandbox에서 실행됩니다. 새 스크립트와 형제 자산은 앱의 `Documents/Crayon` 폴더(`~/Documents/Crayon`, 또는 App Sandbox의 컨테이너 Documents 폴더)에 있습니다. Crayon 자체 데이터는 `~/Library/Application Support/Crayon`에 있습니다. 열기와 저장은 시스템 파일 패널을 사용하며, 사용자가 선택한 읽기/쓰기 자격을 통해 선택한 파일에 대한 접근을 부여합니다. 컨테이너 외부에서 연 스크립트는 그 파일을 읽을 수 있지만 옆에 있는 모듈이나 자산은 읽을 수 없습니다. 파일 선택은 파일만 부여하기 때문입니다. Crayon이 그런 스크립트를 처음 실행할 때 스크립트 폴더에 대한 접근을 요청하고 그 선택을 보안 범위 북마크로 기억하므로, 이후 실행에서 `require`, `dofile`, 상대 자산 경로가 작동합니다. 요청을 취소하면 그 실행 동안 해당 파일은 읽을 수 없습니다. 번들 게임과 튜토리얼은 앱 번들에 있으며 모든 자산을 사용할 수 있습니다. Windows에서 앱 데이터 폴더는 `%APPDATA%\Crayon`이고, Linux에서는 `$XDG_DATA_HOME/crayon`(또는 `~/.local/share/crayon`)입니다.

`.crayon` 스크립트에는 `io`, `os`, `package`, `load`, `loadfile`, `dofile`, `require`가 없습니다. `savepng`, `playmusic`, `playsound`가 유일한 파일 시스템 접근이며 위의 규칙을 따릅니다. `.lua` 스크립트는 실제 전역을 받습니다. `dofile`과 `loadfile`은 위의 다섯 호출처럼 상대 이름을 확인하도록 감싸집니다. `package.path` 앞에는 `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`가 붙으므로 `require`는 CWD 기준 `./?.lua`와 시스템 경로로 대체되기 전에 스크립트 옆을 먼저 찾습니다. `package.cpath`는 그대로입니다. 다른 핵심 함수 — `io.open`, `io.lines`, `os.remove`, `os.rename`, 그리고 나머지 `io`와 `os` — 는 조정되지 않으며 프로세스 작업 디렉터리를 기준으로 유지됩니다.

예를 들어 `/Users/me/art/game.lua`에서 `music.load("sounds/theme.mid")`는 `/Users/me/art/sounds/theme.mid`를 엽니다. 제목 없는 버퍼나 파이프된 stdin에서 같은 호출은 프로세스 작업 디렉터리를 기준으로 `sounds/theme.mid`를 엽니다. 결과가 스크립트 실행 방식에 의존하지 않아야 할 때는 절대 경로를 사용하십시오.

## 음악 (SoundFont를 통한 MIDI)

- `music.load(path)` — `.mid` 곡을 로드합니다. 상대 경로는 스크립트 옆에서 확인됩니다. 파일 경로 섹션을 참조하십시오.
- `music.play()` — 재생 시작.
- `music.pause()` — 재생 일시 정지.
- `music.stop()` — 재생 중지.
- `music.loop(enabled)` — 루프 전환.
- `music.tempo(n)` — 템포 배율 설정.
- `music.volume(v)` — 볼륨을 `0`에서 `2`로 설정(기본 `0.7`). 범위를 벗어난 값은 클램프됩니다. 설정의 음악 마스터 볼륨이 결과에 곱해집니다.
- `music.playing()` — 재생 중이면 true.

음악은 창이 포커스를 잃거나("포커스가 없어도 계속 실행"이 꺼져 있을 때) Crayon이 비활성화되면 자동으로 일시 정지되고, 포커스가 돌아오면 같은 위치에서 다시 시작합니다. 명시적 `music.pause()`는 일시 정지 상태를 유지합니다. 그 환경설정이 꺼져 있으면 두 문서 창 사이에서 포커스를 옮겨도 이전 창의 오디오는 다시 시작되지 않고 중지되며, 이런 식으로 음악이 일시 정지될 때마다 효과음도 멈춥니다. 오디오 출력 장치를 열 수 없으면 `music.load`와 `music.play`는 조용히 성공하고, `music.playing()`은 false로 유지됩니다.

## 사운드 (샘플과 보이스)

- `sound.load(path)` — 사운드를 로드하고 id를 반환합니다. 상대 경로는 스크립트 옆에서 확인됩니다. 파일 경로 섹션을 참조하십시오.
- `sound.play(id, opts?)` — 한 번 재생. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — 보이스를 시작하고 보이스 id를 반환합니다. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — 실행 중인 보이스의 피치 비율을 조정합니다.
- `sound.volume(voice_id, vol)` — 실행 중인 보이스의 볼륨을 조정합니다.
- `sound.stop(voice_id?)` — 보이스 하나를 중지하거나, 생략하면 모든 보이스를 중지합니다.

## 편의 기능 (어린이 친화적)

- `playmusic(path)` — 음악 파일을 로드하고 재생합니다. 상대 경로는 스크립트 옆에서 확인됩니다. 파일 경로 섹션을 참조하십시오.
- `playsound(id or path)` — 사운드 id를 재생하거나 파일을 로드+재생합니다. 경로가 주어지면 상대 경로는 스크립트 옆에서 확인됩니다. 파일 경로 섹션을 참조하십시오.
- `playnote(note, duration?, volume?, attack?, release?)` — 음을 재생합니다(숫자 Hz 또는 "C4" 같은 이름). duration 기본값은 0.3초, volume은 `0`에서 `1`이며 기본 `1.0`입니다. API 버전 2는 선택적 `attack`과 `release` 엔벨로프 시간(초)을 추가합니다: 음은 `attack` 동안 페이드 인하고 마지막 `release` 초 동안 페이드 아웃하며 그 사이에는 최대 볼륨을 유지합니다. `attack` 기본값은 0.01초이고 `release`는 나머지 음 길이입니다. 버전 1에서 둘 중 하나를 전달하면 오류입니다.

## 게임패드

- `gp(name)` — 누르고 있는 동안 true. 버튼: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — 눌린 단계에서 true.
- `gpup(name)` — 뗀 단계에서 true.
- `gpaxis(name)` — -1..1의 축 값. 축: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — 게임패드가 연결되어 있으면 true.

트리거는 컨트롤러와 플랫폼에 따라 버튼(`lt`/`rt`) 또는 축으로 도착할 수 있습니다. 둘 다 확인하는 것이 이식성 있는 선택입니다.

## 출력

- `savepng(path)` — 현재 페이지를 PNG로 저장합니다. 활발히 그려지는 버퍼를 캡처하며, 페이지를 구성한 뒤 `flip()` 전에 호출하십시오. 상대 경로는 스크립트 옆에서 확인됩니다. 파일 경로 섹션을 참조하십시오.
- `fps(n)` — 플립북 프레임 속도 설정.
- `help(topic)` — 도움말 표시. 평면 `.crayon` 주제만 인쇄합니다. 명령 줄 실행은 터미널에 인쇄하고, 창은 일반 출력을 표시하지 않습니다. Lua 전용 주제(`menu`, `music`, `sound`, `window`, `text`, `reset`)는 오류로 보고됩니다.
