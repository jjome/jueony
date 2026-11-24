# NR-17 G069 기본 탭 저장 검수

기준은 `1b357d40f6641f724086f05b46c5e9993eddb055`이다. 고정 엔진 `51a97fdb577378f1`의 base `1a76570e833917d15817415a53c09ad61ab3203f`와 준비 매니페스트의 패치 254개 SHA-256을 대조했다.

| 기존 동작 | 제품·엔진 근거 |
| --- | --- |
| HWPX 구역 기본 탭 | `default-tabs.patch`가 `tabStopVal`에 HWPUNIT 실제값을 기록하고 `tabStop`에는 두 배를 기록한다. 제품의 새 이름 저장·일반 저장·재열기에서 20/40/60pt는 각각 2000/4000/6000이었다. |
| 구역 합치기 | 제품의 구역 병합 후 20pt 설정과 뒤의 별도 60pt 구역이 남았다. HWP·HWPX 각각 다시 열어 같은 페이지 레이아웃을 확인했다. |
| 미정 탭과 줄 캐시 | 두 `tab-placeholder-line-cache` 패치가 폭 미정 탭 문단의 HWPX `linesegarray`와 HWP `PARA_LINE_SEG` 및 헤더 행 수를 저장에서 제외한다. 알려진 탭 너비와 미정 탭으로 분류하지 않는 0폭 메타데이터, 미사용 탭 메타데이터의 캐시는 유지된다. |
| 미편집 HWP raw `BodyText` | 이전 결함 모양의 줄 캐시를 포함한 synthetic raw 섹션도 원본 출처가 유효하면 그대로 직렬화됐다. 본문을 편집한 뒤에는 raw 재사용이 무효화되고 줄 레코드와 헤더 행 수가 함께 제거됐다. |

새 엔진 패치나 제품 코드는 추가하지 않았다. 기존 제품 테스트에 양형식의 디스크 저장·반복 저장·재열기, 구역 합치기와 HWPX XML 검사를 추가했다. 첫 시도에서 탭 포함 문단을 직접 구역 분할하자 기존 편집 정책이 `Unsupported`로 거절했다. 저장 검수는 지원되는 평문 분할·합치기와 별도 미정 탭 시료를 사용했다.

합성 미정 탭 입력 `section-default-tabs.hwpx`의 SHA-256은 `52abb92ba143f6e5547a9bc82a71e9058e48bc717143f685cdedcd52e0f203fc`이다. HWP raw 캐시 재현 섹션은 `8ec302c8459b3f0c2094a747b4b3be81276be7c82edd70f2c59664c03ca9c7b9`였고, 편집 후 캐시가 제거된 섹션은 `b6dc2ce202fffdb97276147a94caff2f7fd0fce758b6144cde58c46f77d20549`였다. 제품 HWPX 반복 저장에서 세 `section*.xml`의 SHA-256이 각각 일치했다. ZIP 컨테이너 전체 해시는 실행 로그에 함께 기록했다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g066-g067/target --test native_section_tabs -- --nocapture
```

Windows GNU 제품 표적 2건과 준비 엔진 연결 하니스 8건이 통과했다. 엔진 자체의 `cargo test --lib g069`는 오프라인 캐시에 `async-trait 0.1.92`가 없어 실행할 수 없었다. 대신 준비 엔진의 `serializer/body_text.rs`, `serializer/hwpx/section.rs`에 있는 8개 G069 사례를 공개 직렬화 API에 연결했다. 하니스는 `build/g069/engine-check`에 있다. 준비 엔진을 `default-features = false`인 경로 의존성으로 사용하며 `cargo test --locked --offline --manifest-path build/g069/engine-check/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g066-g067/target --lib g069 -- --nocapture`로 재실행할 수 있다.

로그는 `build/g069/engine.log`, `product-fingerprints.log`, `engine-harness-final.log`에 있다. 기존 독립 한글 검수는 [109번 기록](../../109-file-preservation-hancom-followup.md)의 정식 63 결과다. 현재 SHA에서 독립 한글 재저장과 복잡한 사용자 정의 탭 조합은 실행하지 않았다.
