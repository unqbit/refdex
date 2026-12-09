# 명령

[README](../README.md) / `docs` — [ARCHITECTURE](ARCHITECTURE.md) · [USING](USING.md) · [COMMANDS](COMMANDS.md) · [VENDOR](VENDOR.md) · [REFMARK](REFMARK.md)

Refdex를 실행하고, 빌드하고, 배포 파일을 만드는 명령을 모아 둔다. 각 명령이 무엇을 하는지는 그 기능의 문서에 있다.

**COMMANDS 패널에 서는 순서는 이 문서에 적힌 순서다.** 패널은 프로젝트의 문서를 경로 순으로 읽고 각 문서 안에서는 위에서 아래로 블록을 모은다. 그러니 자주 쓰는 것을 위에 적으면 패널에서도 위에 선다.

**터미널은 열어 둔 프로젝트 폴더에서 시작한다.** Refdex의 터미널 탭은 지금 선택한 프로젝트의 폴더에서 셸을 띄우므로, 이 문서의 명령들은 그대로 돌아간다. 다른 경로에서 돌린다면 저장소 폴더로 먼저 이동한다 — `cd refdex`.

아래 블록의 **실행 버튼은 누르면 실행한다.** 무엇이 실행될지는 버튼 옆의 블록에 그대로 적혀 있으니, 읽고 나서 누르면 된다. 글자만 필요하면 복사 버튼을 쓴다.

## Refdex 실행

빌드하고 창까지 띄운다. 코드를 고친 뒤 바로 확인할 때 쓴다.

```powershell
cargo run --manifest-path src-tauri/Cargo.toml
```

처음 실행할 때는 크레이트를 내려받느라 몇 분 걸리고, 그다음부터는 몇 초다.

**이미 실행 중인 Refdex가 있으면 먼저 닫는다.** 실행 중인 앱이 자기 실행 파일을 잠그기 때문에, 열어 둔 채로 빌드하면 `액세스가 거부되었습니다`로 멈춘다. `ui/`의 무엇을 고쳤을 때도 다시 빌드해야 한다 — 화면이 통째로 실행 파일 안에 포함되기 때문이다.

## Refdex 빌드

실행 파일만 만든다.

```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml
```

`src-tauri/target/release/refdex.exe`가 나온다. 릴리스 빌드라 콘솔 창이 뜨지 않는다. 이 파일 하나가 그대로 **포터블 버전**이다 — 화면이 실행 파일 안에 있어서 옆에 둘 파일이 없다.

## 테스트 검사

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

터미널에 `53 passed; 0 failed` 형식으로 결과가 나온다(2026-12-09). 하나라도 실패하면 어디가 왜 틀렸는지 함께 출력된다. 창을 띄우지 않고 함수에 값을 넣어 결과만 확인하는 테스트들이다. 보는 것은 이런 것이다 — **폴더**: 경로가 폴더와 프로젝트를 벗어나지 않는지, 스캔이 정션을 따라가지 않는지, 도구의 경로가 저장소 안쪽(`.git`)에 닿지 않는지. **페이지**: 폴더는 틀에 든 페이지에 열고 기계는 열지 않는지, 페이지에만 규칙이 붙는지, 어떤 파일을 어떤 형식으로 내보내는지, 글자로 된 파일과 그렇지 않은 것의 구별, 앞에 표시가 붙은 UTF-16 읽기, `%` 디코딩, 그래프 라이브러리 요청, 앱에서 여는 파일 종류. **History**: 커밋 메시지의 서명 줄 제거, 바뀐 줄이 속한 제목, 바뀐 줄 짝짓기, 바뀐 부분을 단어 중간에서 자르지 않기. **터미널**: 읽다 잘린 글자를 다음 조각까지 기다리기, 흐름을 낱말로 읽기, 셸마다 한 줄을 돌리라는 말을 맞게 고르는지. **AI**: 반쯤 도착한 서버 이벤트를 기다리기, 흐름을 글·토큰·도구 호출·멈춤 이유로 읽기, 제공자의 거절과 중간 오류를 사람이 읽을 말로 옮기기, 대화를 OpenAI 호환 형식으로 옮겨 적고 그 흐름을 같은 차례로 읽기, 제공자가 호출에 붙인 것을 되돌리기, 모델 목록, 너무 길다는 거절을 알아보고 앞선 도구 결과를 비우기, 첨부를 제 형식대로 보내기, 명령의 시간 한도와 출력의 앞뒤 보존, 작업 제한, 사람에게 묻는 선택지와 그 답, 거절한 명령을 돌리지 않기, 답하는 중에 보낸 메시지의 대기와 회수, 설정에 따라 모델에게 알리는 규칙, 대화를 남기는 자리의 이름. **설정**: 연결이 온전한지, 키가 암호화되거나 이 기계 안에만 가는지, 글꼴 목록을 가족마다 한 줄로 이름순으로 내놓는지, 기호 글꼴을 문자표로 가리는지.

앱에 포함되는 코드가 아니다 — `#[cfg(test)]` 안에 있어서 빌드된 실행 파일에는 들어가지 않는다. **테스트는 검사하는 모듈 안에 있다**([D83](ARCHITECTURE.md)) — `serve`에 열, `anthropic`·`answers`·`run`·`settings`에 넷씩, `diff`·`openai`·`round`·`term`·`waiting`에 셋씩, `ai`·`paths`·`talks`에 둘씩, `attach`·`briefing`·`git`·`main`·`scan`·`tools`에 하나씩이다. 한 모듈만 돌리려면 이름을 붙인다.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml serve::
```

## 서식과 린트

러스트 쪽은 그 생태계의 도구가 기준이다([D85](ARCHITECTURE.md)). 코드를 고친 뒤에 둘 다 돌린다.

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml
```

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

`fmt`는 말없이 고치고, `--check`를 붙이면 고치지 않고 어긋난 곳만 보여 준다. `clippy`는 경고 하나라도 있으면 실패한다 — 아무것도 출력하지 않으면 깨끗한 것이다.

**화면 쪽에는 이런 도구가 없다**(`D2`). 모듈이 문법에 맞는지만 이렇게 본다 — 아무것도 출력하지 않으면 전부 통과한 것이다(2026-11-30).

```powershell
Get-ChildItem ui/*.js -Exclude vis-*,xterm* | ForEach-Object { node --check $_.FullName }
```

## 설치 파일 생성

NSIS 설치 파일(`.exe`)을 만든다.

```powershell
cargo tauri build
```

`src-tauri/target/release/bundle/nsis/Refdex_2.0.0_x64-setup.exe`가 나온다 — 3.11MiB(2026-12-09). 파일 이름의 버전은 `Cargo.toml`에서 가져온다(`D31`).

**처음 한 번은 준비가 필요하다.** `cargo install tauri-cli --version "^2" --locked`로 Tauri CLI를 설치하면, 그 CLI가 실제로 설치 파일을 만드는 NSIS 3.13을 `%LOCALAPPDATA%\tauri\NSIS`에 내려받는다. 그래서 첫 실행에는 인터넷이 필요하고, 그다음부터는 내려받은 것을 쓴다.

설치하면 `C:\Program Files\Refdex`에 기계 전체로 들어가고 관리자 권한을 묻는다. 설치 마법사는 영어이고, 마지막 화면의 바탕 화면 바로가기 확인란은 처음부터 체크되어 있다(2026-12-09). 이전에 `.msi`로 설치한 것이 있으면 그것을 지우고 설치하는데, 그 제거 확인 창만 Windows가 OS 언어로 띄운다([D35](ARCHITECTURE.md)).

## 해시 조회

배포할 파일의 `SHA-256`을 구한다. **실제로 배포하는 그 파일**에서 구해야 한다.

```powershell
Get-FileHash .\Refdex_2.0.0_x64-setup.exe -Algorithm SHA256
```

나온 64자리를 내려받는 페이지에 파일과 **나란히** 적는다. 받는 사람이 같은 명령으로 자기 파일을 검사해서 비교하면, 전송 중 손상되거나 변조되지 않았는지 직접 확인할 수 있다. 서명이 없으므로 처음 실행할 때 SmartScreen이 알 수 없는 게시자라며 한 번 가로막는다. 서명을 붙이지 않는 이유는 [D35](ARCHITECTURE.md)에 있다.

**다시 빌드하면 값이 바뀐다.** 같은 코드라도 빌드 시각이 실행 파일에 기록되기 때문이다(`D35`). 배포할 파일을 먼저 정하고, 그 파일에서 해시를 구해서, 그 파일과 함께 올린다.
