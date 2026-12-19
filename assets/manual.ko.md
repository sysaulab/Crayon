# Crayon 설명서

**Crayon**은 그림을 그리고 싶은 사람, 그리고 그림을 움직이고 싶은 사람을 위한 그리기 프로그램입니다. **프로그램**을 써서 그림을 그립니다. 프로그램은 Crayon이 위에서 아래로 차례대로 따르는 명령의 목록입니다.

이 설명서는 기초부터 시작해서 마지막에는 작은 애니메이션 장면을 만듭니다. 집과 해, 그리고 손을 흔드는 가족입니다.

**ESC**를 누르면 페이지가 넘어가고 그림이 보입니다. 다시 **ESC**를 누르면 편집기로 돌아옵니다.

---

## 1. 프로그램은 명령의 목록

프로그램은 요리법과 같습니다. 각 줄이 Crayon에게 한 가지 일을 시킵니다. 순서가 중요합니다. 하늘 다음에 해를 그리면 해가 하늘 위에 나타납니다.

편집기에서 이것을 해 보고 ESC를 누르세요:

```crayon
-- version 2
-- translate clear 지우기
-- translate pen 펜
-- translate fullcircle 채운원

지우기 skyblue
펜 yellow
채운원 800 300 100
```

`지우기`는 페이지를 채웁니다. `펜`은 색을 고릅니다. `채운원`은 꽉 찬 원을 그립니다.

## 2. 도형

Crayon에는 간단한 그리기 명령이 있습니다. 대부분 픽셀 좌표를 받습니다. 캔버스는 **가로 1600 픽셀**, **세로 1200 픽셀**입니다. 왼쪽 위 모서리가 `0 0`이고, x는 오른쪽으로, y는 아래로 커집니다.

| 명령 | 그리는 것 |
|---|---|
| `선 x1 y1 x2 y2` | 직선 |
| `원 cx cy r` | 원의 윤곽 |
| `채운원 cx cy r` | 꽉 찬 원 |
| `타원 cx cy rx ry` | 타원의 윤곽 (버전 2 필요) |
| `채운타원 cx cy rx ry` | 꽉 찬 타원 (버전 2 필요) |
| `사각형 x y w h` | 사각형의 윤곽 |
| `채운사각형 x y w h` | 꽉 찬 사각형 |
| `다각형 x1 y1 x2 y2 ...` | 닫힌 윤곽 |
| `채운다각형 x1 y1 x2 y2 ...` | 꽉 찬 도형 |
| `점 x y` | 단단한 점 하나 |
| `얼룩 x y` | 흐린 점 하나 |

모든 그리기 명령은 마지막에 색을 선택적으로 받을 수 있습니다. 예를 들어
`원 400 300 100 red` 또는 `채운사각형 100 100 300 200 coral`입니다. 색을 생략하면 지금 펜의 색을 씁니다.

간단한 집은 이렇습니다:

```crayon
-- version 2
-- translate pen 펜
-- translate fullrectangle 채운사각형
-- translate fullpolygon 채운다각형

펜 brown
채운사각형 550 600 400 300
펜 red
채운다각형 520 600 750 420 980 600
펜 black
채운사각형 700 760 100 140
펜 lightyellow
채운사각형 590 670 80 80
채운사각형 830 670 80 80
```

## 3. 색

`red`, `skyblue`, `lightyellow`, `light goldenrod yellow` 같은 X11 색 이름을 씁니다. 단어가 여러 개인 이름은 따옴표로 감쌉니다. 16진수 색도 쓸 수 있습니다. `#f00`은 빨강이고 `#FF0000`도 같은 빨강입니다.

```crayon
-- version 2
-- translate pen 펜
-- translate line 선
-- translate fullcircle 채운원

펜 "light goldenrod yellow"
선 100 100 500 500
펜 #2a9d8f
채운원 800 600 120
```

## 4. 변수와 계산

**변수**는 값을 기억해 두었다가 나중에 씁니다. 그래서 그림을 바꾸기 쉬워집니다.

```crayon
-- version 2
-- translate pen 펜
-- translate fullcircle 채운원

cx = 800
cy = 600
r = 120
펜 orange
채운원 cx cy r
```

`+`, `-`, `*`, `/`로 계산할 수 있습니다:

```crayon
-- version 2
-- translate pen 펜
-- translate line 선

x1 = 300
x2 = x1 + 500
펜 blue
선 x1 900 x2 900
```

## 5. 조건에 따라 나누기

`만약`은 어떤 것이 참일 때만 몇 줄을 실행합니다. `아니면`은 그 밖의 경우에 다른 줄을 실행합니다. `끝`이 `만약`을 닫습니다.

```crayon
-- version 2
-- translate if 만약
-- translate then 그러면
-- translate pen 펜
-- translate drawtext 글쓰기
-- translate else 아니면
-- translate end 끝

score = 7
만약 score > 5 그러면
  펜 green
  글쓰기 "잘했어요!"
아니면
  펜 red
  글쓰기 "다시 해 보세요"
끝
```

## 6. 되풀이하기

`반복`은 안쪽 줄을 무언가 멈출 때까지 되풀이합니다. `탈출`은 반복을 빠져나갑니다. `끝`이 반복을 닫습니다.

```crayon
-- version 2
-- translate pen 펜
-- translate loop 반복
-- translate fullcircle 채운원
-- translate if 만약
-- translate then 그러면
-- translate break 탈출
-- translate end 끝

펜 blue
x = 100
반복
  채운원 x 300 20
  x = x + 60
  만약 x > 1000 그러면
    탈출
  끝
끝
```

## 7. 넘겨서 애니메이션 만들기

Crayon은 플립북처럼 프레임을 보여 줄 수 있습니다. `애니켜기`로 시작합니다. `넘기기`를 부를 때마다 Crayon은 지금 그림을 보여 주고 다음 프레임을 기다립니다. `애니끄기`로 멈춥니다.

```crayon
-- version 2
-- translate flipon 애니켜기
-- translate loop 반복
-- translate clear 지우기
-- translate pen 펜
-- translate fullcircle 채운원
-- translate if 만약
-- translate then 그러면
-- translate break 탈출
-- translate end 끝
-- translate flip 넘기기
-- translate flipoff 애니끄기

애니켜기 30
frame = 0
반복
  지우기 skyblue
  펜 yellow
  채운원 200 + frame * 8 300 80
  frame = frame + 1
  만약 frame > 100 그러면
    탈출
  끝
  넘기기
끝
애니끄기
```

`애니켜기` 뒤의 숫자는 프레임률입니다. 1초에 30프레임입니다.

`반복`이 `넘기기` 없이 2초 넘게 돌면 Crayon이 그것을 멈추고 오류를 보여 줍니다. 애니메이션 반복 안에 `넘기기`를 넣거나, 반복이 더 일찍 끝나게 하세요.

## 8. 하나의 장면: 집과 해와 가족

이제 모두 모아 봅시다. 이 프로그램은 집과 해와 세 사람을 그립니다. 해는 하늘을 가로지르고 사람들은 손을 흔듭니다.

```crayon
-- version 2
-- translate flipon 애니켜기
-- translate loop 반복
-- translate clear 지우기
-- translate pen 펜
-- translate fullcircle 채운원
-- translate line 선
-- translate fullrectangle 채운사각형
-- translate fullpolygon 채운다각형
-- translate if 만약
-- translate then 그러면
-- translate else 아니면
-- translate end 끝
-- translate flip 넘기기

애니켜기 30
frame = 0
sunx = 250

반복
  지우기 skyblue

  -- 해와 빛
  펜 yellow
  채운원 sunx 240 90
  선 sunx - 140 240 sunx - 100 240
  선 sunx + 100 240 sunx + 140 240
  선 sunx 100 sunx 140
  선 sunx 340 sunx 380
  선 sunx - 100 140 sunx - 70 170
  선 sunx + 100 140 sunx + 70 170
  선 sunx - 100 340 sunx - 70 310
  선 sunx + 100 340 sunx + 70 310

  -- 땅
  펜 green
  채운사각형 0 900 1600 300

  -- 집
  펜 brown
  채운사각형 550 600 400 300
  펜 red
  채운다각형 520 600 750 420 980 600
  펜 black
  채운사각형 700 760 100 140
  펜 lightyellow
  채운사각형 590 670 80 80
  채운사각형 830 670 80 80

  -- 사람들
  wave = frame % 20

  펜 black
  채운원 1120 760 35
  선 1120 795 1120 910
  선 1120 910 1090 990
  선 1120 910 1150 990

  채운원 1320 740 35
  선 1320 775 1320 900
  선 1320 900 1290 980
  선 1320 900 1350 980

  채운원 1220 850 25
  선 1220 875 1220 960
  선 1220 960 1200 1010
  선 1220 960 1240 1010

  -- 흔드는 팔
  만약 wave < 10 그러면
    선 1120 830 1070 780
    선 1120 830 1170 830
    선 1320 810 1270 760
    선 1320 810 1370 810
    선 1220 900 1190 860
    선 1220 900 1250 870
  아니면
    선 1120 830 1070 830
    선 1120 830 1170 780
    선 1320 810 1270 810
    선 1320 810 1370 760
    선 1220 900 1190 870
    선 1220 900 1250 860
  끝

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  넘기기
끝
```

해가 움직이는 것은 `sunx`가 프레임마다 바뀌기 때문입니다. 팔이 움직이는 것은 `wave`가 두 자세 사이를 오가기 때문입니다. `반복`이 새 프레임을 계속 그리고 `넘기기`가 그것을 보여 줍니다.

## 9. 글자

`글쓰기`는 커서 위치에 글자를 쓰고 다음 줄로 이동합니다:

```crayon
-- version 2
-- translate pen 펜
-- translate drawtext 글쓰기

펜 black
글쓰기 "안녕하세요!"
글쓰기 "Crayon은 글자도 쓸 수 있어요."
```

글자 스타일은 `굵게`, `기울임`, `밑줄`, `얇게`, `매우굵게`, `좁게`, `넓게` 같은 단어입니다.

```crayon
-- version 2
-- translate drawtext 글쓰기

글쓰기 "큰 소식" 굵게
글쓰기 "조용한 메모" 기울임
```

색 이모지도 쓸 수 있고, 이모지는 자기 색을 지킵니다: `글쓰기 "Hi 😀🇨🇦1️⃣"`. 이모지 가족, 국기, 키캡, 피부색은 하나의 모양으로 그려집니다.

중국어, 일본어, 한국어도 됩니다: `글쓰기 "你好 こんにちは 안녕하세요"`. 한자는 중국어 글꼴, 가나는 일본어 글꼴, 한글은 한국어 글꼴을 씁니다.

## 10. 잘못되었을 때

프로그램에 실수가 있으면 Crayon이 파일과 줄을 알려 주고, 그 줄을 표시한 채 편집기로 돌아갑니다.

흔한 실수:

| 실수 | 어떻게 할까요 |
|---|---|
| `펜 blurple` | 실제 X11 색 이름이나 16진수 색을 쓰세요 |
| `선 10 20` | `선`에는 숫자 네 개가 필요합니다 |
| `원` | `원`에는 숫자 세 개가 필요합니다 |
| `끝`이 빠짐 | 모든 `반복`과 `만약`을 `끝`으로 닫으세요 |
| 반복이 멈추지 않음 | `탈출`로 빠져나가거나 애니메이션 반복에 `넘기기`를 넣으세요 |

`도움말` 명령은 명령 목록을 보여 줍니다. 편집기 안에서 `도움말("원")`은 한 명령의 자세한 설명을 보여 줍니다.

## 11. 다음으로

색이나 집 크기, 해의 속도를 바꿔 보세요. 사람이나 별이나 구름을 더 넣어도 좋습니다. 익숙해지면 완전한 Lua 언어를 쓸 수 있는 `.lua` 스크립트도 쓸 수 있습니다.

**즐겁게 그려 보세요!**
