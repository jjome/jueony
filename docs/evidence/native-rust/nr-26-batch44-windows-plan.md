# NR-26 44차 Windows 검수 준비

기준 `75892fb26`. N016 `f2f211afe 88332f2b4`, N006 `c3df5d478 74f06c172`, G113 시험 전용 `f9eac60b4`, G038 `975727a45 5faeee4df`를 순서대로 충돌 없이 적용했다. 고정 소스 `04098f3c8407db0fe2e4bd8b2339ba53a88204a8`, 트리 `5a01028f405ea0aadc0e5d2f881c98c3c593165a`, `build/nr26/batch44-preparation/product.tar` SHA-256 `6dea0092262ff7fa903ec294c3ead78e16f69eed37fbf57c1e2ae42af29323d3`. 43차 앱·DOCX 통과·래퍼 실패와 5da2d0b6 ZIP·영수증·corpus.log, 안정 G038 8개를 포함한 2792개 경로 지문을 보존 목록에 기록했다.

N016 고정 합성 `apps/editor-native/tests/fixtures/n016-overlapping-fields.hwpx` SHA-256 `9d6d60e37bb57c497386e7df4b76d9de2fbea12d193d97901057551bfd58b06b`이다. 래퍼의 겹침 거절 및 독립 필드 대조와 nested UTF-8 캐럿, G113 DocInfo 두 표적, G038 평면 셀 양형식 두 표적을 준비했다. 앱 등록 후보는 N016 두 제어, N006 형제/독립 부모 세 표적, 평면 셀과 기존 미주 각 양형식 및 본문 대조로 10건이다. 실제 FQN은 링크 후 `--list`에서 확정한다.

안정 머리말·각주·꼬리말·미주 양형식 사본을 유지했다. 새 `flat-cell-order.hwp/.hwpx`의 원본 지문 및 #05 슬롯 종료 신호 대기 중이다. PowerShell 구문 검사와 `git diff --check` 통과. 타입·링크·런타임은 미실행이다.

## 실제 고정 실행

`04098f3c8407db0fe2e4bd8b2339ba53a88204a8`에서 `run-core-approved.ps1 -IsolatedSlotConfirmed`와 `run-file.ps1`을 순차 실행했다. 88332f2b4의 고정 HWPX가 아카이브에 포함됐고 앱·래퍼 Cargo.lock은 기준과 일치했다. 공식 257 Windows GNU 일반·격리 타입 및 격리 앱 단일 링크는 종료 0이었다.

- 앱 실제 등록 정확 8/10. N016 소유·방향 및 양형식 재열기, N006 형제/독립 부모 세 표적, G038 양형식 미주·본문 대조 통과. G038 평면 셀 HWP/HWPX 모두 101. `window_body_style.rs:2705`에서 고정 문단 주소의 읽기 결과가 `Ok("")`, 기대 `Ok("독립 본문")`이었다. 해당 지점 뒤 양성·보호 HWND 검사는 미확인이다.
- 공식 래퍼 빌드 종료 0. 정확 5/6 통과. N016 겹친 필드 거절·독립 필드, UTF-8 중첩 캐럿, G038 평면 셀 양형식, G113 HWP 단일 슬롯 raw delta가 통과했다. G113 opaque/언어 순서는 `body_fonts_hwp_proof.rs:180`에서 조작 DocInfo 입력에 `None`을 기대한 음성 단언이 실패했다(101). HWP 사용자 메뉴는 이 증명 범위에 없다.

5da2d0b6 키트와 43차 결과 및 안정 G038 12개를 포함한 2796개 경로/지문이 앱·래퍼 뒤 각각 차이 0이었다. 읽기 전용 시료 사본 20개도 차이 0. 새 평면 시료 SHA-256은 정상 HWP `d5db1b05f8a841b4b4c4581c5c4b794bdf75eb80d0f7e891c3ccb6c7e4f8dbda`, HWPX `11417c969f91d7738ead94816e764e9bd8ad14bab42000919b159dca907572ef`, 보호 HWP `b975441d6cd18cb6b1be706460b513c20824eb206b82f7a3618e400f2634c04c`, HWPX `9f83795dbaff7905c6b2189ae97a0015ce4325cb3259f95c60826f0e74bc4740`. 한글 2024, 실계정, 운영 설치와 물리 장치는 미실행이다.

| build/nr26/batch44-preparation 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 9e0eeaf124034db1e015b332b4547106db02bf2465b9cf72545bff8343b07409 |
| optional-wrapper.exe | 48e582f015d569512fb64bbde2e538fa47893d9d913cfbdb89a8c867859cb83f |
| approved-hwnd/g038_native_flat_cell_style_order_hwp.stderr.log | 2b1d0ae9ce1a22dc47c3417ec7d8c3035f968968351880fc09ab0b4d0d76056a |
| approved-hwnd/g038_native_flat_cell_style_order_hwpx.stderr.log | 549e550d009dc37b35111b14e0195bcece90eca3b9defe2dacd59b2d5fb4b184 |
| g113_hwp_doc_info_oracle_preserves_opaque_records_and_language_order.log | 65464a6e4fa58c87323598eebed747a63c652586f264be3b6a241acfd3be371d |
