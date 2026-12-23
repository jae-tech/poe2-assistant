# POE2 Companion

Path of Exile 2에서 복사한 아이템을 읽어, 내 캐릭터에게 나은지와 팔 만한지를 게임 위에 보여주는 Windows 앱입니다. Grinding Gear Games, 카카오게임즈와 관련 없는 비공식 개인 도구입니다. 게임사가 허용을 보증한 프로그램이 아니며, 사용에 따른 책임은 사용자에게 있습니다.

## 쓰는 법

1. **설정 > 로그인과 게임 연동**에서 카카오에 한 번 로그인해 두면, 홈의 **게임 시작**이 스타터 실행까지 이어서 합니다. 버튼을 대신 누르는 방식이라 계정 제재 위험이 있습니다([ADR-003](docs/adr/0003-launcher-and-auth.md)).
2. **캐릭터**에서 **계정에서 불러오기**를 누르면 로그인한 계정의 캐릭터와 착용 중인 장비를 불러옵니다. 이름, 직업, 레벨은 게임 로그 파일에서도 읽습니다. 저항은 **캐릭터**에서 입력합니다.
3. **캐릭터 > 빌드 파일**에서 사용 중인 빌드의 `.build` 파일을 고르고, 부위별로 읽은 기준이 맞는지 확인합니다. 파일이 없으면 능력치 화면에서 빌드 유형을 고릅니다.
   빌드 파일이 있으면 홈의 **지금 할 일**에 급히 바꿀 것 3개가 나옵니다. 젬은 앱이 읽을 수 없으므로, 맞춘 뒤 **완료**를 눌러 두면 그다음 레벨의 변경만 알려 줍니다.
   **캐릭터 > 찍은 패시브**는 게임 로그에 남은 패시브를 빌드 파일과 비교해, 빠뜨린 것과 다음에 찍을 것을 보여 줍니다([ADR-008](docs/adr/0008-roadmap.md)). 이름을 한국어로 보려면 아래의 용어집이 필요합니다.
4. 게임에서 착용 중인 장비에 마우스를 올려 `Ctrl+C`로 복사하고 `F2`를 누른 뒤, 오버레이에서 해당 부위로 등록합니다.
5. 새 아이템을 `Ctrl+C`로 복사하면 추천, 판매 가치, 시세가 마우스 옆에 바로 나타나고, 마우스를 옮기면 사라집니다. 설정에서 끌 수 있습니다. 자세히 보려면 `F2`(분석) 또는 `F3`(비교)를 누릅니다. 오버레이가 떠 있는 동안에는 복사만 해도 그 아이템으로 바뀝니다. `F6`은 비슷한 매물을 검색한 거래소를 게임 위에 띄웁니다. `F4`는 오버레이와 거래소 창을 닫습니다.
6. **가이드**는 게임 로그에서 받은 퀘스트 보상과 찍은 전직 패시브를 찾아 표시하고, 남은 보상과 다음에 갈 시련을 알려 줍니다. 로그에 없는 것은 직접 표시합니다.
7. 분석한 아이템의 **강화 안내**는 옵션, 퀄리티, 홈, 룬 순서로 더 할 수 있는 것과 타락시켜도 되는지를 알려 줍니다. 비용은 비교하지 않습니다.
8. 혼돈의 시련에서는 선택지에 마우스를 올려 설명이 보일 때 `F7`을 누릅니다. 화면을 한 번 캡처해 글자를 읽고, 세 선택지를 모두 읽으면 내 캐릭터에게 덜 불리한 것을 추천합니다. 고른 것은 오버레이나 **가이드 > 혼돈의 시련 선택지**에서 기록합니다. Windows에 한국어가 설치되어 있어야 합니다.

**설정 > 데이터와 개인정보**에서 내 PC의 한영 용어집(`poe2-glossary.json`)을 불러올 수 있습니다. 없어도 설치된 사전으로 동작합니다. 용어집은 이 저장소와 설치 파일에 들어 있지 않습니다.

오버레이는 위쪽 막대로 옮기고 아래쪽 양 모서리로 크기를 조절합니다. **고정**은 옮기기와 크기 조절을 막습니다. **클릭 통과**를 켜면 클릭이 게임에 전달되며, `F9`나 트레이 메뉴로 해제합니다. 앱을 다시 켜면 항상 해제되어 있습니다.

창을 닫아도 트레이에서 계속 동작합니다. 완전히 끄려면 트레이 아이콘을 오른쪽 클릭해 **종료**를 누릅니다. 새 버전은 앱이 자동으로 받아 설치하고, 바뀐 내용은 **업데이트** 탭에 나옵니다.

단축키는 설정에서 바꿀 수 있습니다. F키만 지정한 단축키는 게임이 실행 중일 때만 작동하고, 게임이 꺼져 있으면 다른 프로그램이 그 키를 그대로 씁니다. 게임은 테두리 없는 창 모드로 두세요. 한국어와 영어 클라이언트의 아이템 정보를 읽습니다.

## 지금 되는 것과 안 되는 것

기획안 12장의 첫 스프린트까지 구현했습니다. 지도 분석, 로컬 AI는 아직 없습니다.

- 빌드 파일이 있으면 부위별 메모와 PoB2로 계산한 스킬 피해로 판단합니다. 판단 방법과 한계는 [ADR-005](docs/adr/0005-build-file-and-pob.md)에 있습니다.
- 아이템 점수는 검증 전 가설입니다. 규칙은 [`rules.json`](crates/data-catalog/data/rules.json)에 있습니다.
- 혼돈의 시련 선택지의 위험도도 검증 전 가설입니다. 한국어 화면만 읽습니다([ADR-011](docs/adr/0011-trial-choices.md)).
- 옵션 사전은 104개입니다. 모르는 옵션은 추측하지 않고 "인식 못 함"으로 표시합니다.
- 플라스크와 호신부는 착용 중인 것과 비교만 합니다. 비교 기준은 검증 전 가설입니다([ADR-013](docs/adr/0013-flasks-and-charms.md)).
- 주얼은 옵션이 내 빌드에 도움이 되는지와 등록한 주얼 중 어느 것과 바꿀지를 봅니다. 반경 안의 패시브 수는 알 수 없습니다. 화폐, 룬, 젬, 경로석처럼 착용하지 않는 아이템은 쓰는 곳과 시세를 알려 줍니다([ADR-014](docs/adr/0014-jewels-and-goods.md)).
- 고유 아이템과 화폐류의 시세는 [poe.ninja](https://poe.ninja/docs/api)의 글로벌 시세입니다. 희귀 장비는 시세가 없어 거래소에서 비슷한 매물을 직접 봅니다.
- 희귀 장비의 **판매 가치**는 많이 찾는 옵션이 함께 있는지만 봅니다. 가격이 아니며, 실제 매물과 비교해 보지 않은 가설입니다([ADR-012](docs/adr/0012-resale.md)).

## 실행 (Windows)

준비: [Rust](https://rustup.rs) (설치 중 묻는 Visual Studio C++ 빌드 도구 포함), Node.js 22 이상, [pnpm](https://pnpm.io/installation) 10.

```powershell
cd apps/desktop
pnpm install
pnpm tauri dev      # 개발 실행
pnpm tauri build    # 설치 파일 만들기 (target/release/bundle/nsis)
```

PoB2 계산까지 넣으려면 Git Bash와 gcc(MinGW-w64)가 있는 곳에서 계산 프로그램을 먼저 모읍니다. 없으면 앱은 메모의 기준만으로 판단합니다.

```powershell
bash engine/build.sh       # target/engine/windows
cd apps/desktop
pnpm tauri build --config src-tauri/tauri.engine.conf.json
```

## 새 버전 내보내기

1. `Cargo.toml`, `apps/desktop/package.json`, `apps/desktop/src-tauri/tauri.conf.json`의 버전을 올립니다.
2. `apps/desktop/changelog.json` 맨 위에 그 버전의 바뀐 내용을 적습니다. 새 기능은 `added`에, 버그 수정은 `fixed`에 한 줄에 한 가지씩 40자 이내로 적습니다. 전에 어떻게 잘못 나왔는지, 내부 이름, 원인은 적지 않습니다. 업데이트 탭에 그대로 나옵니다.
3. `main`에 합치면 CI가 검사를 통과한 버전의 서명한 설치 파일을 GitHub 릴리스로 올리고, 설치된 앱들이 받아 갑니다.

방법과 서명 키는 [ADR-006](docs/adr/0006-updates.md)에 있습니다.

## 검사

```powershell
cargo test --workspace     # Rust 테스트. 화면용 타입(src/lib/bindings)도 다시 만듭니다.
cargo test -p pob -- --ignored   # engine/build.sh를 실행한 뒤 PoB2 계산 확인
cd apps/desktop
pnpm check
pnpm test
```

## 구조

| 위치 | 역할 |
| --- | --- |
| `crates/domain` | 아이템, 장비, 캐릭터 자료형 |
| `crates/game-log` | 게임 기록에서 내 캐릭터 찾기 |
| `crates/item-parser` | 복사한 글을 아이템으로 변환 |
| `crates/data-catalog` | 옵션 사전과 감정 규칙 |
| `crates/item-value`, `build-fit`, `market` | 서로 섞지 않는 세 가지 판단 |
| `crates/campaign` | 캠페인의 영구 보상, 전직 시련, 입장 아이템 판단 |
| `crates/enhance` | 더 할 수 있는 강화, 맞는 룬, 타락 여부 안내 |
| `crates/capture` | 화면을 한 번 캡처해 글자 읽기 (Windows) |
| `crates/trial` | 읽은 글자에서 혼돈의 시련 선택지를 찾아 비교 |
| `crates/build-file` | 게임 빌드 파일과 부위별 메모 읽기 |
| `crates/roadmap` | 빌드 파일과 비교해 지금 할 일 3개 고르기 |
| `crates/pob`, `engine` | PoB2를 별도 프로그램으로 실행해 스킬 피해를 물음 |
| `crates/analysis` | 세 판단을 모아 추천 하나를 고름 |
| `crates/persistence` | SQLite 저장 |
| `apps/desktop` | Tauri 앱과 SvelteKit 화면 |

결정 기록은 [`docs/adr`](docs/adr), 사용한 외부 자료는 [`docs/policy/assets-and-data.md`](docs/policy/assets-and-data.md)에 있습니다.
