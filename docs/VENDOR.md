# 포함한 라이브러리

[README](../README.md) / `docs` — [ARCHITECTURE](ARCHITECTURE.md) · [USING](USING.md) · [COMMANDS](COMMANDS.md) · [VENDOR](VENDOR.md) · [REFMARK](REFMARK.md)

Refdex가 기대는 남의 것을 전부 적는다 — 포함한 파일, 화면 안에 직접 넣은 것, 앱이 빌드될 때 들어가는 것, 그리고 기계에 깔려 있어야 하는 것까지. **왜** 포함하는지는 [ARCHITECTURE 결정 기록](ARCHITECTURE.md)의 `D14`에 있고, 그래프 것을 어떻게 건네는지는 `D9`에 있다.

Refdex 자신은 **Apache-2.0**이다. 전문은 뿌리의 `LICENSE`에, 아래 것들의 고지는 `NOTICE`와 `ui/LICENSES/`에 있다 — 셋 다 `.md`가 아니라 이 화면에서는 열리지 않는다.

| 파일 | 버전 | 라이선스 | 무엇을 그리나 | 크기 |
| :--- | :--- | :--- | :--- | ---: |
| `ui/xterm.mjs` | `@xterm/xterm` 6.0.0 | MIT | 터미널 화면 | 344,970 |
| `ui/xterm-addon-fit.mjs` | `@xterm/addon-fit` 0.11.0 | MIT | 패널 크기에 맞춰 행·열 수를 다시 센다 | 1,967 |
| `ui/xterm.css` | `@xterm/xterm` 6.0.0 | MIT | 터미널 화면의 스타일 | 7,112 |
| `ui/vis-network.min.js` | 9.1.6 | Apache-2.0 와 MIT | 지식 그래프 | 702,611 |

고지가 파일 안에 없는 것은 `ui/LICENSES/`에 따로 둔다 — `xterm.txt`다. `vis-network.min.js`와 `xterm.css`는 머리글에 제 고지를 품고 있어 그 파일을 그대로 두는 것이 고지다(2026-11-21).

## 실행 파일 안에 들어가는 것

`src-tauri/Cargo.toml`이 무엇을 쓰는지 쥐고 `Cargo.lock`이 어느 버전인지 쥔다. 아래는 지금 잠겨 있는 버전이다(2026-12-09 `Cargo.lock`과 맞춰 보았다).

| 크레이트 | 잠긴 버전 | 무엇에 쓰나 |
| :--- | :--- | :--- |
| `tauri` | 2.13.0 | 창, 자체 프로토콜, 앱 껍데기 |
| `tauri-plugin-dialog` | 2.9.0 | 폴더·셸·첨부 파일을 고르는 창 |
| `portable-pty` | 0.9.0 | 가짜 터미널 |
| `keyring-core` | 1.1.0 | AI 키를 OS의 비밀 저장소에 둔다([D80](ARCHITECTURE.md)) |
| `windows-native-keyring-store` | 1.1.0 | 그 저장소가 윈도우의 자격 증명 관리자다(〃) |
| `tauri-plugin-opener` | 2.7.3 | 웹 주소를 이 시스템의 브라우저에 넘긴다([D109](ARCHITECTURE.md)) |
| `reqwest` | 0.13.5 | AI 제공자 호출. 기본 기능을 끄고 기본 TLS(`rustls`)와 시스템 프록시만 켰다([D89](ARCHITECTURE.md)) |
| `tokio` | 1.54.1 | AI가 부른 명령을 돌리고 시간을 잰다. Tauri가 이미 쓰는 것에서 `process`·`time`·`sync`·`io-util`·`rt` 기능만 켰다([D97](ARCHITECTURE.md)) |
| `fontdb` | 0.24.0 | 설정창의 글꼴 칸에 내놓을 이 기계의 글꼴 목록. 기본 기능을 끄고 `std`·`fs`만 켰다([D129](ARCHITECTURE.md)) |
| `base64` | 0.23.1 | 첨부를 제공자에게 보낼 때. `reqwest`가 이미 쓰는 것을 직접 불렀다([D99](ARCHITECTURE.md)) |
| `serde` | 1.0.229 | 화면에 건네는 것을 JSON으로 |
| `serde_json` | 1.0.157 | 〃 |
| `percent-encoding` | 2.3.2 | `refdex://` 주소의 퍼센트 값을 푼다. Tauri가 이미 쓰는 것을 직접 불렀다([D136](ARCHITECTURE.md)) |
| `windows-sys` | 0.61.2 | 셸·명령·창틀이 부르는 윈도우 API의 선언. 손으로 적지 않는다([D136](ARCHITECTURE.md)) |
| `webview2-com` | 0.39.1 | 웹뷰의 우클릭 메뉴에서 항목을 줄인다. Tauri가 이미 쓰는 것을 직접 불렀다([D139](ARCHITECTURE.md)) |
| `windows-core` | 0.62.2 | 그 웹뷰 인터페이스를 바꿔 쥐고 항목 이름을 읽는다(〃) |

빌드에 쓴 것은 `rustc 1.98.1`이다(2026-11-21).

## 기계에 설치되어 있어야 하는 것

받아 두지도 넣지도 않는다. 없으면 그 자리만 까닭을 적고 멈춘다 — 무엇이 멈추는지는 [ARCHITECTURE](ARCHITECTURE.md)의 "바탕에 기대는 것"에 있다.

| 무엇 | 확인한 버전 | 없으면 |
| :--- | :--- | :--- |
| `git` | **시작 화면이 물어본다** | History 탭이 까닭을 적는다 |
| WebView2 | 윈도우 11에 기본으로 깔려 온다. **Edge 브라우저와는 다른 프로그램이다** — 따로 깔리고 버전도 따로 간다 | 창이 서지 않는다 |
| 셸 | `powershell.exe`, 설정에서 고른 프로그램이 있으면 그것 (윈도우), `$SHELL` (그 밖) | 터미널 탭이 까닭을 적는다 |
| 글꼴 | `Segoe UI Variable`·`Sitka Text`·`Georgia`·`Consolas`는 윈도우 11에 깔려 온다. `Cascadia Mono`(SIL OFL)는 깔려 있으면 쓴다 | 다음 글꼴로 내려간다. 마지막은 `serif`·`monospace`라 글자는 늘 나온다 |

**글꼴은 포함하지 않는다.** 이름으로 호출하고 없으면 다음 글꼴로 넘어간다(`D44`). 글꼴 파일은 커서 실행 파일에 그만큼 붙는데, 깔린 것으로 같은 값을 얻을 수 있으면 포함할 이유가 없다. 그래서 이 줄의 글꼴은 **기대는 것이지 가진 것이 아니다** — 없는 기계에서도 글자는 나오고 모양만 달라진다.

버전을 적어 두는 것은 올릴 때 기준이 되라는 뜻이다. 돌려 확인한 것에는 날짜가 붙어 있고, 날짜 없는 줄은 파일을 읽어 안 것이다.

시작 화면의 `WebView` 줄은 **WebView2 런타임의 버전**이지 Edge 브라우저의 버전이 아니다. user-agent에서 짐작하지 않고 Tauri에게 묻는다(`webview_version`). 이 기계에서는 `158.0.4370.61`이 섰다(2026-12-09).

**다만 실행 중인 버전은 이 문서가 쥐지 않는다.** 문서에 베껴 적은 숫자는 적은 날에만 맞고 그다음부터는 조용히 틀리기 때문이다. Refdex와 Tauri의 버전은 빌드할 때 코드에 박히고, `git`과 웹뷰는 쓸 때 물어본다 — 넷 다 **시작 화면**에 선다(2026-11-21). 이 문서가 쥐는 것은 **무엇을 골랐고 왜 골랐으며 어떻게 올리나**다.

## 직접 넣은 것

파일로 두지 않고 `ui/icons.js` 안에 선 데이터만 옮겨 적은 것이다. 몇 개뿐이라 파일을 늘릴 값이 없었다.

| 어디서 | 라이선스 | 무엇을 | 어디에 |
| :--- | :--- | :--- | :--- |
| [Lucide](https://lucide.dev) | ISC | `send-horizontal` `play` `pause` `square` `x` `copy` `check` `arrow-left` `panel-left` `settings` `folder` `arrow-up` `rotate-ccw-clock` `paperclip` `undo-2` `chevron-down` `chevron-up` `search` `git-commit-horizontal` `message-square` `terminal` `file-text` | `ui/icons.js`의 `ICONS` |

`https://github.com/lucide-icons/lucide`의 `icons/<이름>.svg`에서 가져왔다(2026-11-20, `send-horizontal` `pause` `search` `git-commit-horizontal` `message-square` `terminal` `file-text`는 2026-12-05, `settings`는 2026-12-07, `rotate-ccw-clock` `undo-2`는 2026-12-09). `24×24` 격자에 선 굵기 `2`로 그려진 것을 그대로 옮기고, 14px로 세우느라 굵기만 `2.25`로 올렸다. 하나를 고쳤다. `panel-left`는 왼쪽 띠를 채운 사각형을 하나 더 얹어, 패널이 있을 때 차 있고 접으면 비게 했다(`D78`). 늘릴 때는 이 표에 더한다 — 수가 많아지면 그때 파일로 뺀다.

**설정창의 `About`이 이 목록을 보여 준다.** 버전을 올릴 때는 거기도 같이 고친다 — 그 화면은 읽는 폴더가 아니라 앱 자신의 것을 말하므로 이 문서를 읽어 오지 않고 제 안에 들고 있다([D71](ARCHITECTURE.md)).

## 우리가 그린 것

창 아이콘은 남의 것이 아니다. Refdex와 같은 **Apache-2.0**이다.

| 파일 | 무엇 |
| :--- | :--- |
| `src-tauri/icons/icon.svg` | 원본. `32` 격자, 네모난 모서리 |
| `src-tauri/icons/icon.ico` | 창과 실행 파일이 쓰는 것. `16 24 32 48 64 128 256`을 한 파일에 담았다 |
| `src-tauri/icons/icon.png` | `512`. 창이 아닌 바탕에서 쓴다 |
| `src-tauri/icons/installer-header.bmp` | 설치 마법사 가운데 화면들의 머리 그림. `150×57`, 흰 바탕에 아이콘 `40` |
| `src-tauri/icons/installer-sidebar.bmp` | 설치 마법사 첫 화면과 끝 화면의 왼쪽 그림. `164×314`, 앱 화면을 그렸다. 읽은 폴더도 문서 이름도 들어 있지 않다 |

그림은 **이 앱의 화면 배치**다 — 왼쪽 기둥이 위아래로 갈리고, 가운데가 서고, 오른쪽 문서 패널만 색이 다르다. 네모 다섯뿐이고 곡선도 선도 없다.

| 무엇 | 자리 (32 격자) | 색 | 화면의 어느 값 |
| :--- | :--- | :--- | :--- |
| 버전 | `1,1` `30×30` | `#181818` | `--panel` |
| 왼쪽 위 | `5,5` `6×12` | `#3d3d3d` | `--lit` |
| 왼쪽 아래 | `5,19` `6×8` | `#3d3d3d` | `--lit` |
| 가운데 | `13,5` `6×22` | `#3d3d3d` | `--lit` |
| 오른쪽 | `21,5` `6×22` | `#58a6ff` | `--accent` |

기둥 너비는 모두 `6`, 기둥 사이는 모두 `2`, 판(plate) 안쪽 여백은 네 변 모두 `4`다. 숫자가 전부 정수라 `16 32 64 256`으로 줄여도 칸 경계가 픽셀 사이에 끼지 않는다.

**색은 앱 화면의 것 그대로다.** 셋 다 스타일시트의 변수에서 가져온다 — 바탕은 패널의 색, 기둥은 밝히는 색, 오른쪽 하나는 강조색이다. 아이콘이 제 색을 따로 쥐면 화면의 색을 고칠 때마다 아이콘이 조용히 옛말을 하게 된다. 특히 오른쪽 기둥은 **링크와 같은 파랑**이라, 앱의 표가 앱 안의 색과 같은 말을 한다.

옆 그림 속 앱 화면도 같은 값으로 그린다 — 패널 이름은 화면과 같은 고정폭이다. 설치 마법사 그림 둘은 **BMP여야 하고 크기가 정해져 있다** — NSIS가 그렇게 받는다. 머리 그림 `installer-header.bmp`는 `150×57`로 각 화면의 위 띠에, 옆 그림 `installer-sidebar.bmp`는 `164×314`로 첫 화면과 마지막 화면의 왼쪽에 선다. 글씨는 그림 옆에 얹히므로 그림 안에 글씨 자리를 비워 둘 필요가 없다. 주지 않으면 NSIS의 기본 그림이 들어간다.

**픽셀은 같은 숫자를 보고 한 번 더 그렸다.** 이 기계에 SVG를 픽셀로 바꾸는 도구가 없기 때문이고, 네모뿐이라 둘이 어긋날 데가 없다. `icon.svg`를 고치면 `.ico`와 `.png`도 다시 그려야 한다 — 그 일을 하는 도구는 두지 않았다. 빌드한 실행 파일에서 아이콘을 도로 꺼내 보니 `#181818`·`#3d3d3d`·`#58a6ff` 셋뿐이었다 — 크기마다 격자에서 새로 그리므로 줄이면서 생기는 중간색이 없다(2026-11-22). **아이콘만 고치면 실행 파일에는 들어가지 않는다** — 빌드 스크립트가 다시 돌아야 하므로 `src-tauri/build.rs`를 건드려 다시 돌린다(2026-11-22).

## 버전을 어떻게 확인했나

- **vis-network** — 머리글에 `@version 9.1.6`이라고 적혀 있고, 그래프를 만드는 도구가 `graph.html`에 적어 두는 `sha384` 해시와 바이트까지 일치한다.
- **xterm 셋** — npm 레지스트리의 `@xterm/xterm@6.0.0`과 `@xterm/addon-fit@0.11.0` 묶음에서 `lib/xterm.mjs`, `css/xterm.css`, `lib/addon-fit.mjs`를 그대로 꺼냈다. 받은 묶음은 레지스트리가 적은 `sha512` 무결성 값과 맞았다(2026-12-07). 둘 다 다른 파일을 들여오지 않는 ES 모듈이라 터미널 탭을 처음 열 때 `import()`로 읽는다. `xterm.css`는 그 전에 두었던 것과 바이트까지 같았다.

## 받아 온 주소

| 파일 | 주소 |
| :--- | :--- |
| `ui/vis-network.min.js` | `https://unpkg.com/vis-network@9.1.6/standalone/umd/vis-network.min.js` |
| `ui/xterm.mjs` · `ui/xterm.css` | `https://registry.npmjs.org/@xterm/xterm/-/xterm-6.0.0.tgz` |
| `ui/xterm-addon-fit.mjs` | `https://registry.npmjs.org/@xterm/addon-fit/-/addon-fit-0.11.0.tgz` |
| 나머지 | 적어 두지 않았다 |

## 같은 파일인지 보는 값

포함한 파일이 그대로인지, 다시 받은 것이 같은 파일인지 이 값으로 본다. base64로 적은 `sha384`다.

```text
ui/xterm.mjs               sha384-8Xik+BkzF4UFDtZa8HkUiQ0FE/Xl+03xMuv69uQB3ichDzm8dWs4kPRihQxSZDiY
ui/xterm-addon-fit.mjs     sha384-0/1EW6dUPoaun7dgdlOtb5Wk8x5UQRW6hYM3ihuCCnaA2Xd4HwMFcn378RpxmoAc
ui/xterm.css               sha384-n2n7twoohnW+d3myBKaUgl7DSiwidw6MkQy9oesGzkPpMjejKRR3XlnD+5yCdtBD
ui/vis-network.min.js      sha384-Ux6phic9PEHJ38YtrijhkzyJ8yQlH8i/+buBR8s3mAZOJrP1gwyvAcIYl3GWtpX1
```

## 버전을 올릴 때

1. 지금 버전을 위 표에서 본다. 최신 버전은 npm 레지스트리에서 본다.
2. 받아서 `ui/`에 덮고, **이 문서의 버전·크기·해시를 같은 변경 안에서 고친다.**
3. 버전을 모르는 것은 올릴 때 버전을 아는 것으로 바꿔 기준을 만든다.
4. `vis-network`를 올리면 `src-tauri/src/serve.rs`의 `GRAPH_LIB_TAGS`에 적힌 버전도 같이 고친다. `graph.html`이 요청하는 버전과 일치할 때만 우리 파일로 바꿔 전달하기 때문이다(`D9`).
5. 바뀐 자리만 앱에서 본다 — xterm은 터미널 패널, vis-network는 `FILE` 탭에 뜬 그래프다.

Apache-2.0은 고지를 요구한다. `vis-network.min.js`는 머리글에 저작권과 라이선스를 품고 있고, 그 파일을 그대로 두는 것이 그 고지다 — 지울 일이 없다.
