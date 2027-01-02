# 외부 자산과 데이터

| 항목 | 위치 | 출처와 조건 |
| --- | --- | --- |
| Pretendard | npm `pretendard` | SIL OFL 1.1 |
| Noto Serif KR | npm `@fontsource/noto-serif-kr` | SIL OFL 1.1 |
| 앱 아이콘, 메뉴 아이콘, 추천 테두리 | `src-tauri/icons`, `Icon.svelte`, `app.css` | 이 프로젝트에서 직접 그림 |
| 옵션 사전 | `crates/data-catalog/data/stats.json` | 직접 작성. 문구는 실제로 복사한 아이템 글과 공개 자료(poe2db.tw, Exiled Exchange 2, repoe-fork/poe2)로 확인. 문구는 Grinding Gear Games의 것. 일반 접두어와 접미어, 타락 옵션은 낚싯대를 빼고 모두 있고, 모독 옵션과 베이스 고유의 고정 옵션은 일부만 있음 |
| 주얼 옵션과 비중 | `crates/data-catalog/data/jewel-stats.json` | 직접 작성. 문구와 수치 범위는 repoe-fork/poe2의 게임 자료로 확인했고, 실제로 복사한 주얼과 맞춰 본 적은 없음. 비중은 직접 정한 가설. 문구는 Grinding Gear Games의 것([ADR-014](../adr/0014-jewels-and-goods.md)) |
| 직업과 전직 이름 | `apps/desktop/src/lib/classes.ts` | 직접 작성. 1.0 기준 이름을 poe2db.tw와 인벤 글로 확인 |
| 퀘스트 보상과 시련 조건 | `crates/campaign/data/campaign.json` | 직접 작성. 1.0 기준 사실을 여러 공개 글로 맞춰 보고, 이름은 poe2db.tw의 한국어 표기로 확인([ADR-009](../adr/0009-campaign.md)) |
| 보스 공략 | `crates/campaign/data/bosses.json` | 직접 작성. 1.0 기준 공개 공략을 비교해 새로 씀. 이름은 poe2db.tw의 한국어 표기로 확인([ADR-018](../adr/0018-bosses.md)) |
| 룬과 영혼 핵 | `crates/enhance/data/augments.json` | 추천에 쓰는 것만 골라 정리. 이름과 수치는 repoe-fork/poe2의 게임 자료 1.0.0.5.3에서 확인. 문구는 Grinding Gear Games의 것([ADR-010](../adr/0010-enhance.md)) |
| 플라스크와 호신부 종류 | `crates/data-catalog/src/flasks.rs` | 직접 정리. 이름과 요구 레벨은 PoB2의 1.0 자료와 게임의 한국어 표기로 확인. 호신부의 순서는 직접 정한 가설([ADR-013](../adr/0013-flasks-and-charms.md)) |
| 혼돈의 시련 선택지 | `crates/trial/data/trial.json` | 이름, 등급, 문구는 1.0 기준으로 poe2db.tw의 한국어 표기에서 확인. 문구는 Grinding Gear Games의 것. 위험도와 설명은 직접 정한 가설([ADR-011](../adr/0011-trial-choices.md)) |
| 세케마의 시련 방, 고난, 은혜 | `crates/trial/data/sekhema.json` | 이름과 문구는 2026-12-25에 poe2db.tw의 한국어 표기에서 확인. 문구는 Grinding Gear Games의 것. 위험도와 설명은 직접 정한 가설([ADR-021](../adr/0021-sekhemas.md)) |
| 유물과 유물 제단 | `crates/trial/data/relics.json` | 제단의 칸은 poe2db.tw, 유물의 크기와 옵션 문구는 공개된 게임 데이터 정리(repoe-fork/poe2)에서 확인. 문구는 Grinding Gear Games의 것. 옵션의 비중은 직접 정한 가설([ADR-021](../adr/0021-sekhemas.md)) |
| 글자 인식 시험 화면 | `crates/capture/tests/screens` | 직접 그림. 게임 화면이 아님 |
| 감정 규칙 | `crates/data-catalog/data/rules.json` | 직접 정한 가설 |
| 판매 가치 기준 | `crates/item-value/data/resale.json` | 부위별로 많이 찾는 옵션은 직접 정한 가설. 기준 수치는 repoe-fork/poe2의 게임 자료 1.0.0.5.3에 있는 옵션 등급에서 고름([ADR-012](../adr/0012-resale.md)) |
| 기본 아이템 필터 | `crates/loot-filter/data/neversink-soft.filter` | NeverSinkDev/NeverSink-Filter-for-PoE2 1.0.3의 0-SOFT, MIT. 라이선스 글은 같은 폴더와 설치 폴더의 `engine/licenses`에 있음([ADR-019](../adr/0019-item-filter.md)) |
| 부위별로 붙을 수 있는 옵션 | `crates/data-catalog/data/pool.json` | repoe-fork/poe2의 게임 자료 1.0.1.2.2에서 같은 폴더의 `make-pool.mjs`로 뽑음. 문구는 Grinding Gear Games의 것([ADR-020](../adr/0020-best-mods.md)) |
| 무기 DPS와 방어 수치의 비교 기준 | `crates/data-catalog/data/tops.json` | 위 옵션 자료와 repoe-fork/poe2의 베이스 수치 1.0.1.2로 같은 폴더의 `make-tops.mjs`가 계산([ADR-012](../adr/0012-resale.md)) |
| 옵션의 한영 이름 | `crates/loot-filter/data/affixes.json` | repoe-fork/poe2의 게임 자료 1.0.0.5.3에서 옵션 이름과, 이름이 겹치는 옵션의 수치 범위만 뽑음. 이름은 Grinding Gear Games의 것 |
| 한국어 테스트 아이템 | `crates/item-parser/tests/fixtures/ko` | 게임에서 직접 복사한 글 20개 |
| 영어 테스트 아이템 | `crates/item-parser/tests/fixtures/en` | 게임 형식에 맞춰 지어낸 글 |

앱 아이콘의 원본은 `src-tauri/icons/source`의 SVG입니다. `icon.svg`는 64px 이상, `icon-16.svg`부터 `icon-48.svg`까지는 그 크기의 픽셀에 맞춰 따로 그린 것입니다. `icon.ico`는 이 그림들을 묶은 것이며, Tauri가 첫 그림을 창 아이콘으로 쓰므로 32px를 맨 앞에 둡니다.

아래는 저장소에 넣지 않고 `engine/build.sh`가 고정된 버전으로 내려받아 설치 파일에만 담습니다. 라이선스 글은 설치 폴더의 `engine/licenses`에 있습니다.

| 항목 | 출처와 조건 |
| --- | --- |
| Path of Building 2 | PathOfBuildingCommunity/PathOfBuilding-PoE2, MIT. 안에 든 게임 데이터는 Grinding Gear Games의 것. `base64.lua`는 GNU Library GPL이라 빼고 대체함 |
| LuaJIT, luautf8 | MIT |
| 한국어 옵션, 아이템, 젬 이름 | Kvan7/Exiled-Exchange-2, MIT. 문구는 Grinding Gear Games의 것 |

한영 용어집(`poe2-glossary.json`, 패시브 이름 포함)은 저장소, PR, 릴리스, 설치 파일 어디에도 넣지 않습니다. 플레이어가 자기 PC에 있는 파일을 설정에서 고르면 앱이 자기 폴더에 복사해 두고 읽습니다. 문구는 Grinding Gear Games의 것입니다. 앱이 게임 파일에서 직접 만들거나 읽지는 않습니다.

아이템 이미지는 저장소와 설치 파일에 없습니다. 앱이 처음 보여줄 때 `web.poecdn.com`이나 `assets.poe.ninja`에서 내려받아 플레이어의 PC에만 저장합니다. 이미지는 Grinding Gear Games의 것이며, 돈을 받는 용도로 쓸 수 없습니다([ADR-017](../adr/0017-item-pictures.md)).

그 밖의 게임 이미지, 글꼴, 소리도 들어 있지 않습니다. `stats.json`의 `koEvidence`는 한국어 문구를 무엇으로 확인했는지 나타내며, `unconfirmed`는 아직 실제 글로 확인하지 못했다는 뜻입니다.
