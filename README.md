# POE2 Companion

Path of Exile 2에서 복사한 아이템을 읽어, 내 캐릭터에게 나은지와 팔 만한지를 게임 위에 보여주는 Windows 앱입니다. Grinding Gear Games, 카카오게임즈와 관련 없는 비공식 개인 도구입니다. 게임사가 허용을 보증한 프로그램이 아니며, 사용에 따른 책임은 사용자에게 있습니다.

## 쓰는 법

1. **캐릭터**에서 레벨, 저항, 빌드 유형을 입력합니다.
2. 게임에서 끼고 있는 장비에 마우스를 올려 `Ctrl+C`로 복사하고 `Alt+A`를 누른 뒤, 오버레이에서 해당 자리로 등록합니다.
3. 새 아이템을 `Ctrl+C`로 복사하고 `Alt+A`(분석) 또는 `Alt+C`(비교)를 누릅니다. `Alt+X`는 오버레이를 닫습니다.

단축키는 설정에서 바꿀 수 있습니다. 게임은 테두리 없는 창 모드로 두세요. 한국어와 영어 클라이언트의 아이템 글을 읽습니다.

## 지금 되는 것과 안 되는 것

기획안 12장의 첫 스프린트까지 구현했습니다. 시세 자동 조회, 런처, 지도와 콘텐츠 분석, OCR, 로컬 AI는 아직 없습니다.

- 자체 가치 점수는 검증 전 가설입니다. 규칙은 [`rules.json`](crates/data-catalog/data/rules.json)에 있습니다.
- 옵션 사전은 72개입니다. 모르는 옵션은 추측하지 않고 "해석 못 함"으로 표시합니다.
- 시세는 직접 기록한 가격만 보여줍니다.

## 실행 (Windows)

준비: [Rust](https://rustup.rs) (설치 중 묻는 Visual Studio C++ 빌드 도구 포함), Node.js 22 이상, [pnpm](https://pnpm.io/installation) 10.

```powershell
cd apps/desktop
pnpm install
pnpm tauri dev      # 개발 실행
pnpm tauri build    # 설치 파일 만들기 (target/release/bundle/nsis)
```

## 검사

```powershell
cargo test --workspace     # Rust 테스트. 화면용 타입(src/lib/bindings)도 다시 만듭니다.
cd apps/desktop
pnpm check
pnpm test
```

## 구조

| 위치 | 역할 |
| --- | --- |
| `crates/domain` | 아이템, 장비, 캐릭터 자료형 |
| `crates/item-parser` | 복사한 글을 아이템으로 변환 |
| `crates/data-catalog` | 옵션 사전과 감정 규칙 |
| `crates/item-value`, `build-fit`, `market` | 서로 섞지 않는 세 가지 판단 |
| `crates/analysis` | 세 판단을 모아 추천 하나를 고름 |
| `crates/persistence` | SQLite 저장 |
| `apps/desktop` | Tauri 앱과 SvelteKit 화면 |

결정 기록은 [`docs/adr`](docs/adr), 사용한 외부 자료는 [`docs/policy/assets-and-data.md`](docs/policy/assets-and-data.md)에 있습니다.
