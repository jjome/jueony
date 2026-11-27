# NR-26 104차 stock 및 진단 오버레이

검수 소스 `8b5e8c1cd334524836d51992ecfc637592948883`, 트리 `1af7891277fcbbc05f06db2f977e07b6b9da2949`. 정규 258 `bc7528ec27af3a28` 매니페스트 SHA-256 `d7bc87b768f4564cd515e2c1bd19cb04301813a932e59514595370046a5a88f2`. Windows GNU release locked/offline/jobs 1과 기존 단일 mutable target을 사용했다. Stock은 래퍼 시험 패치만 사용했다. 별도 오버레이는 정규 사본에 A022·N013·G132 엔진 패치 3개를 적용했고 정확히 6개 엔진 경로가 바뀌었다. N013 래퍼 시험 패치와 각 원본 SHA는 진단 매니페스트에 있다.

최초 stock·overlay 래퍼 컴파일은 같은 A022 홀짝 로그의 `LowerHex` E0277로 종료 101이었다. 원시를 보존하고 SHA-256 바이트별 16진수 표기에만 한정해 교정했다. 교정 최초 stock 표기 실행에서 공용 Cargo target이 overlay 엔진을 재사용해 overlay 전용 로그와 예상 반대 결과가 나왔다. 해당 실행은 stock 판정에서 제외했다. 기존 target 안에서 rhwp의 codegen 단위를 별도 지정해 실제 stock 엔진이 `fresh=false`로 컴파일되도록 한 뒤 세 표적을 다시 실행했다. 교정 작업 후 두 사본의 최초 래퍼 소스를 복원하고 지문을 대조했다.

| 레이어 | exact | 건수 / 종료 / 결과 |
| --- | --- | --- |
| Stock | A021 Screen owner | 1 / 0. 양형식 `BodySource` 유지. HWPX만 편집 저장 전/파서 재열기 저장 줄 있음/없음과 baseline 불일치 |
| Stock | A022 전체 페이지 | 1 / 0. HWP 레이아웃 동일 및 상속 꼬리말 1/1. HWPX 기존 레이아웃 차이, 상속 조회 거절, 런 0/1 재현 |
| Stock | A022 홀짝 | 1 / 0. 기존 재열기 결과와 rollback 확인 |
| Overlay | A022 전체 페이지 | 1 / 0. 양형식 상속 주소·런 1/1·전체 레이아웃·원복 대조 통과 |
| Overlay | A022 홀짝 | 1 / 0. 홀·짝별 세 지문과 기존 strict 차이가 stock과 동일. 추가 파생 구역 dirty 기록 0 |
| Overlay | N013 끝 스타일 | 1 / 0. 양형식 동일·자간·색·next 단언 통과 |

A021 같은 편집 인스턴스에서는 생성 전후 줄 벡터와 baseline이 동일했다. HWPX 차이는 parser 전후 줄 벡터가 있음/없음으로 바뀌는 경계에서 재현됐다. A022·N013 결과는 stock/진단 래퍼 범위다.

G132 직접 링크와 probe는 종료 0이었다. 두 시료 × 병합·분할 네 조합 모두 편집과 소비 키 `0/0/2/0`, page 0 cold 1회, 소비 1회 `tac-host-current`, Screen/Print lowering, hit-test clone-hit 3회와 소유 단언을 확인했다. 후행 본문 문단 1 대조도 통과했다. 전체 필터 로그에서 Screen은 `cold → consume → lower` 순서로 소비 이벤트가 중간에 기록됐다. 기존 readme의 borrow 바로 다음 lowering 조건을 전체 추적 행에 문자 그대로 적용하면 0/4다. tree/lower 계보만 따로 집계하면 4/4에서 Screen과 Print가 해당 borrow에 연결됐다. 두 판정과 원시를 각각 보존했다.

공식·stock·overlay 엔진 인벤토리, 프로젝트 파일, 두 합성 시료와 B103 지문은 해당 층의 전후 비교에서 일치했다. 원시는 `build/nr26/batch104-story`, 최종 stock은 `build/nr26/batch104-story-stock-cache-fix`, overlay 및 probe는 `build/nr26/batch104-story-digest-fix`에 있다.

통합 검토는 Screen의 cold borrow와 lowering 사이에 같은 빌드의 소비 행이 오는 순서를 직접 검사했다. 네 조합에서 `borrow-cold → consume → lower Screen`, `borrow-hit → lower Print`, hit-test의 `clone-hit` 세 건이 각 조회 구간에 속했다. probe는 동일한 저장 줄이 유지되고 Screen·Print·hit-test가 중첩 셀과 후행 본문을 같은 소유로 읽는다고 단언했다. 93차에서 관측한 8→4 DIP의 크기 차이와 그 원인은 이 진단에서 다시 측정하지 않았다. A022의 실제 Agent 승인과 N013의 앱 스타일 검증은 별도 시험이 남아 있다.

최초 실패와 최종 실행 원시 191개를 프로젝트의 `build/nr26/preserved-batch104`에 보존했다. 복사한 각 원시의 SHA-256과 검토 판정표는 `reviewed.json`에 있다.

| 증거 | SHA-256 |
| --- | --- |
| 진단 매니페스트 | `bb3466c5ee1cbfa98ea737ee3c5d673ec0608075811f2cbafa46384747541621` |
| 공식 인벤토리 | `1189193d5f1df29948ec95281534c36c6d6bb80b2669ce41b755e2fdb0d037a0` |
| overlay 인벤토리 | `bb79b3aa0fb510434c14226b095841165cfac3ca4c287505b104096d6743aee8` |
| stock EXE | `e971b5986af2706daa469a398fc70a88d823de3ee23e16940d59b2c60b752da7` |
| overlay EXE | `2ecc72957c798d121e8a8ed18d311a3051e6e50687b7620fb8a202fbb3a232a5` |
| G132 EXE | `5e0086e8baeb254b32c2e071dcf2797fedb87acf7caee231e6038e9158747aee` |
| 최종 래퍼 결과 | `e406b7610ca3b83846e9b3c9f8912c42c1c9ab2399c9ead520cc1d4deb69ee7a` |
| G132 원시 stderr | `4ace9f446ca6c64e7e1cee759db0b8a3b87ec574156dc6e14a5f5f83bb40681a` |
| 통합 원시 목록 | `ca5e1abaa347513679d4c10f330e17f4d72f2a1fd8cedb18664ef61a4f1a54d8` |
| G132 통합 판정표 | `16bf61a2e46586421f067c31257a0728e0ceb3948e3ac0627aac60b8248eab95` |
