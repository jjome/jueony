# NR-22 N034 · HWP/HWPX 표 숫자와 인용 위치

기준 커밋은 `8b06b04652f4c22429a1571f452077825a5a148b`다. [정규 회귀 테스트](../../../apps/editor-native/src/reference_native_selection.rs)는 임시 업무에 연결한 폴더에서 동일 문서를 HWP와 HWPX로 저장하고 각각 한 파일을 선택한다. 두 선택에서 모두 제외한 파일에도 같은 숫자가 있으며 읽기 콜백으로 미선택 파일의 접근을 검사한다.

- 정확 문자열 `47,500`은 본문 한 문단, 표의 대상 셀, 오른쪽 셀, 아래쪽 셀에서 각각 한 건 발견돼야 한다. 각 인용의 구역, 표 앵커와 컨트롤, 행·열, 셀 문단, UTF-8 바이트 범위, 결과 표시 위치와 미리보기 문자열을 대조한다.
- 질문 순위에서 같은 행의 항목명과 대상 셀의 '승인' 및 금액이 함께 맞는 셀이 첫 결과여야 한다. 미리보기와 선택 후 인용을 각각 확인해 `승인 😀 47,500원` 원문, 업무·폴더·파일 경로, 원본 SHA-256이 일치하는지 검사한다.
- 두 형식 모두 미리보기 전후의 문서 바이트를 비교한다. 테스트 데이터는 실행할 때 합성한다.

고정 엔진과 Windows GNU 도구가 준비된 환경에서 아래 필터를 실행한다. `CARGO_TARGET_DIR` 및 시험 프로필은 격리된 작업 트리 안에 둔다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n034/cargo-target --bin jueony-editor-native reference_selection_dialog::native::tests -- --test-threads=1
```

2026-11-25 Windows GNU Rust 1.93.1에서 로컬 의존성 캐시로 고정 엔진, 래퍼, 앱 라이브러리와 바이너리 테스트를 빌드했다. 준비 엔진의 패치 253개를 SHA-256으로 대조하고 기준 체크아웃의 추가 패치 native-preview-cached-page-tree.patch를 검증·적용했다. 실행 명령은 아래와 같다.

    build/nr22-n034/reference-window-tests.exe reference_selection_dialog::native::tests --test-threads=1 --nocapture

3건 통과. 신규 테스트 한 건에서 HWP·HWPX 각 4개 정확 일치 위치와 각 1개 질문 순위 첫 결과를 확인했다. 기존 두 건은 선택 범위, 원본 변경·삭제·손상·복구, 프로필 재개방과 접근 거절을 검증했다. 검색·인용 동작의 회귀가 재현되지 않아 변경은 테스트와 증거 기록에 한정했다.

- 테스트 로그 build/nr22-n034/test.log · SHA-256 814b28a399c7464270795c925df364ce6297cd285587025674960df2763843a4
- 엔진 로그 build/nr22-n034/engine.log · SHA-256 ccbb4e0f7522aff9d87172929729a1d1dfd73f3c5671ac762d1b89b423017b3e

검증 범위는 Windows 앱 바이너리의 내부 검색, 결과 위치 포맷터, 인용 미리보기 및 후속 선택이다. 실제 창 입력, 중첩·병합 표, 원본 문서 캐럿 이동, 모델 응답 검증은 별도 범위다. 합성 문서와 폐기 프로필만 사용했다.
