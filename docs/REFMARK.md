# Refmark

[README](../README.md) / `docs` — [ARCHITECTURE](ARCHITECTURE.md) · [USING](USING.md) · [COMMANDS](COMMANDS.md) · [VENDOR](VENDOR.md) · [REFMARK](REFMARK.md)

**Refmark**는 Refdex가 쓰는 마크다운 라이브러리다. 마크다운 글자를 받아 HTML 글자를 돌려준다. 파일은 [`ui/refmark.js`](../ui/refmark.js) 하나이고, 브라우저가 그대로 읽는 ES 모듈이다. **아무것도 들여오지 않고 부르는 쪽의 상태를 보지 않는다** — 그래서 Refdex가 아닌 페이지에서도 파일 하나만 옮기면 쓴다. 라이선스는 Refdex와 같은 Apache-2.0이다([LICENSE](../LICENSE)). 왜 직접 짰는지는 결정 기록 [D7·D68](ARCHITECTURE.md)에, 이름을 붙여 떼어 낸 까닭은 [D138](ARCHITECTURE.md)에 있다.

## 읽는 범위

- **CommonMark 0.31.2**를 규격이 적은 두 단계 읽기대로 읽는다. 먼저 줄을 블록(제목·문단·인용·목록·코드·표)으로 나누고, 그다음 블록 안의 표시(강조·링크·그림·코드)를 짝짓는다.
- **GFM에서는 셋을 더했다** — 표(칸 정렬 포함), 할 일 목록, `~~` 취소선.
- 표준은 출발점이다. Refmark만의 기능을 더할 수 있고, 더하면 이 문서에 적는다.

얼마나 표준과 같은지는 Refdex를 개발하면서 공식 예제로 잰다([D57](ARCHITECTURE.md)). 그 검사는 개발 도구이고 라이브러리에는 들어 있지 않다.

## 쓰는 법

```js
import { mdToHtml } from "./refmark.js";

element.innerHTML = mdToHtml(text);
```

| 함수 | 받는 것 | 돌려주는 것 |
| :--- | :--- | :--- |
| `mdToHtml(src)` | 문서 | HTML 문자열 |
| `mdInline(src)` | 한 줄 | 블록으로 감싸지 않은 한 줄 서식의 HTML |
| `mdWords(src)` | 한 줄 | 서식을 읽고 뺀 글자 — 그려졌을 때 그 줄이 말하는 것 |
| `mdFences(src)` | 문서 | 펜스 코드 블록의 목록. 하나마다 `head`(그 앞에 나온 마지막 제목, 없으면 `null`), `lang`(펜스 줄의 첫 낱말, 소문자), `body`(끝 공백을 뺀 내용) |
| `dataPicture(u)` | 주소 | 그림을 담은 `data:` 주소인지 |

`mdFences`는 문서를 그릴 때와 같은 규칙으로 읽는다. 그래서 여기서 고른 블록은 화면에 펜스로 그려진 것과 정확히 같다.

## 규격과 다르게 하는 것

일부러 다르게 둔 것이다. 문서는 읽는 것이지 실행하는 것이 아니고, 문서를 보여 주는 페이지는 보여 주는 것보다 훨씬 많은 일을 할 수 있을 수 있다.

| 무엇 | Refmark가 내놓는 것 |
| :--- | :--- |
| 문서에 쓴 HTML | **글자로 보인다.** 주석은 브라우저처럼 지운다 |
| `javascript:` `vbscript:` `data:` 링크 | 따라가지 않는 링크 — `class="dead"`, `title`에는 그 scheme만 적는다. 무엇이 적혀 있었는지 보이도록 링크 자리는 남긴다 |
| `file:` 링크 | `href` 없이 `data-file`에 주소를 그대로 담는다. 열지 말지는 쓰는 쪽이 정한다 |
| 그림 | `src` 대신 `data-src`에 주소를 담는다. 상대 경로를 어디에 맞출지는 쓰는 쪽이 정한다. 그림을 담은 `data:` 주소는 받고, 안전하지 않은 주소는 `[설명]` 글자로 둔다 |
| 펜스 코드 블록 | `<pre data-lang="…">`로 언어를 단다 |
| 표의 칸 정렬 | 가운데와 오른쪽만 `style="text-align:…"`로 단다 — 왼쪽은 칸이 원래 서는 자리다. 페이지의 콘텐츠 정책이 인라인 `style`을 막으면 정렬이 빠진다([D36](ARCHITECTURE.md)) |
| 할 일 상자 | 누를 수 없는 체크박스(`disabled`)이고, 그 항목에 `class="task"`가 붙는다 |

## 쓰는 쪽이 할 일

- `data-src`를 읽어 `src`를 채운다.
- `data-file`이 붙은 링크를 어떻게 할지 정한다.
- `class="dead"` 링크와 `data-lang`이 붙은 블록을 어떻게 꾸밀지 정한다.

Refdex에서는 이 일을 `ui/doc.js`가 한다. 어떤 펜스가 셸인지 고르는 것(`SHELL`)도 Refmark가 아니라 `ui/doc.js`의 일이다.

## 들이지 않은 것

- **GitHub만의 확장** — 맨 주소 링크, 각주, 알림 블록. 규격 밖이다([D68](ARCHITECTURE.md)).
- **흐름도** — 그리지 않는다([D135](ARCHITECTURE.md)). `mermaid` 펜스도 코드 블록으로 남는다.
