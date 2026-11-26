# NR-12 N006 위쪽 중첩 표 캡션의 끝 한글 편집

기준은 로컬 `b23dd058928761190609b9b8f7a863e20d2aff12`이며 준비 엔진은 공식 256패치 `2d33cc40da36477e`다. 합성 HWP와 HWPX에서 `과일 표 🍎 설명서`에 끝의 `용`을 추가하거나 `서`를 삭제했다.

1826의 로컬 수동 승인에서 검증된 위쪽 가운데 한 줄만 허용한다. 두 문자열은 완성형 한글과 공백, 독립 이모지 하나로 이루어지며 끝에서 완성형 한글 한 글자만 바뀐다. 기존 한 줄 소유 검사와 셀 내부 전체 포함 검사를 사용한다. 변경 전후 캡션의 끝 위치와 너비는 바뀔 수 있지만 가운데 위치, 높이, 문서 모델과 리소스, 나머지 조판은 일치해야 한다. 다른 텍스트나 이웃 셀과 겹치거나 재열기 검증에 실패하면 커밋하지 않는다. 기존 ASCII 계약과 AI·반복 업무 동작은 이전 함수를 그대로 사용한다.

## 재현

- 고정 엔진을 준비한 Windows 작업트리에서 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml table_projection::paper_boundary_tests -- --test-threads=1 --nocapture`.
- 격리 Windows 하니스에서 `cargo test --offline --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_n006_ --test-threads=1 --nocapture`.
- 이번 실행은 동일 엔진 매니페스트·Cargo 잠금 파일을 대조하고 기존 Windows GNU 오프라인 의존성을 재사용한 단일 표적 빌드다. 작업트리의 `build/nr12-n006-hangul`에 드라이버 및 원시 로그를 보관한다.

## 래퍼 결과

`table_projection::paper_boundary_tests` 5개 통과. 두 형식 모두 대상의 전체 한 줄이 단일 소유 런이었다. 추가 전후와 삭제 전후의 가운데는 약 287.733333 DIP, y는 165.92 DIP였다. 캡션을 제외한 쪽·이웃 셀의 위치, 글꼴·크기·굵기·기울기, 모델 및 리소스 대조가 일치했다. 공개 한글 포트의 양형식 추가·삭제, 동형식 인코딩/재열기, 체크포인트 원복을 통과했다. 같은 입력은 기존 ASCII 포트에서 거절됐다.

`wrapper.log` SHA-256은 `0d630596e9425fc2a7070a909850ad4471f24ce392d129aaa2097f98babc43be`다. 별도 읽기 대조 `cli.log` 및 `readback.log`에는 양형식의 이모지, 가운데 정렬, 저장 줄 하나와 동일한 한글 글꼴 참조를 기록했다.

## 편집기 검사

편집 서비스 라이브러리와 1826 격리 대상의 `rustc --test --emit=metadata` 형 검사를 통과했다. HWND 시험은 실제 메뉴 선택, 별도 승인, 취소·길이 오류·보호·동일 바이트 파일 교체·업무 변경으로 인한 무변경, 새 사본의 동형식 재열기 및 Undo/Redo 검사를 포함한다.

다른 컴파일러가 없는 상태에서 4,072,612 KiB와 4,711,740 KiB의 여유를 연속 확인한 뒤 `run-hwnd-focused.ps1`로 표적 바이너리 하나를 링크했다. 폐기용 격리 프로필에서 다음 두 시험을 실행해 2개 모두 통과했다. 소요 시간은 15.14초다.

- `native_n006_edits_positioned_caption_after_approval`은 HWP/HWPX 합성 문서에서 1826 승인창의 실제 기존·새 캡션, 한글 끝 한 글자 추가·삭제, 취소·무효 길이·보호·동일 바이트 파일 교체·업무 변경의 무변경 및 Undo 미생성, 원본 바이트, 새 사본 재열기, Undo/Redo를 확인했다.
- `native_n038_records_and_replays_split_top_caption`은 동일 바이너리에서 기존 ASCII 스키마 26의 HWP/HWPX 기록·재생과 보호·거절을 확인했다.

`hwnd.log` SHA-256은 `08220eea1f6cca530570c6403b2f25693a830dec10d7c698ce7a17869cfa4f13`, 바이너리 `n006.exe` SHA-256은 `f2c6d58725deab0c10919bd53953db803639c440bf9cef250abbc8beb9a076a4`다.

별도 한글 앱과 실제 공급자는 사용하지 않았다.
