# G038 Rust 래퍼의 문단 스타일 순서 이동

기준 `993066f9015241518a527c74f6408d5994972d52`. 고정 준비 엔진 `51a97fdb577378f1`을 재사용했다. 기존 WASM 스타일 이동과 달리 Rust `rhwp-wrap`에는 공개 순서 이동 포트가 없었다. 이 변경은 일반 본문을 대상으로 `Document::move_paragraph_style(from, to)`를 제공한다.

스타일의 배열 위치를 이동하고 모든 다음 스타일 ID와 승인된 본문 문단의 스타일 ID를 같은 매핑으로 변환한다. 스타일 ID 0과 범위 밖 인덱스는 `InvalidRange`다. 다음 ID가 달라진 정의만 원시 STYLE 레코드를 재생성하고, ID가 달라진 구역만 원시 BodyText 캐시를 비운다. 자원과 구역의 적용 후 상태가 계획과 다르면 복구한다.

표·특수 영역, 해석되지 않는 STYLE/DocInfo 레코드, 잠긴 정의, 모델 재직렬화와 불일치하는 변경 대상 BodyText 등은 `UnsupportedContent`다. 고정 HWPX 파서가 생성하는 표준 기본 호환·금칙 문자·문서 연결 옵션·변경 추적 설정은 허용하지만, 기본 HWP 시드의 확장 변경 추적 데이터는 거절했다. 해당 제약을 우회해 기존 HWP를 자동 변환하지 않는다.

합성 본문의 두 구역, 기본 문단 스타일과 사용자 스타일, 이동 범위 바깥에서 그중 하나를 참조하는 제3의 스타일을 사용했다. 성공 시료는 정규 HWPX 저장·재열기로 초기화하고 각 형식으로 직렬화했다. 공개 래퍼 호출 후 별도 문서로 재열어 순서, 맞교환된 다음 링크, 제3의 링크, 다른 구역의 문단 ID와 두 문단의 원문을 확인했다. 체크포인트 복원은 편집 전 저장 바이트와 일치했다. 같은 위치 이동은 무변경이다. 일반 문서에서 이동 가능한 것을 확인한 후 동일 입력의 표 추가와 불투명 STYLE 기록을 각각 거절했다.

| Windows GNU 오프라인 검사 | 결과 | 로그 |
| --- | --- | --- |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 3 --lib g038 -- --nocapture` | 2건 통과 | `build/rhwp-wrap/g038-roundtrip.log` |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 3 --lib` | 106건 통과 | `build/rhwp-wrap/g038-wrapper-lib.log` |

Rust 1.93.1과 기존 격리 `build/rhwp-wrap/g113-target`을 사용했다. 일반 앱 UI, 확장 변경 추적 및 특수 영역의 재배치, 독립 한글 검증은 후속 범위다.
