# NR-13 A024 머리말·꼬리말 내부 굵게 승인

기준 `a7b81141f55beab7a75eb11c9c9d5147ac123ee5`, 준비 엔진 `14adbbf83c779371` 255패치. 기존 수동 명령은 전체 단일 글자 모양에 굵게 하나를 적용한다. 내부 typed 확인은 기존 쓰기 전 검사의 단일 문단·글자 모양·렌더 줄 조건을 공유해 저장된 굵기 상태를 읽는다. 적용은 기존 쓰기, 원자적 복구와 Undo를 사용한다.

현재 본문 쪽의 구역이 직접 소유한 전체 쪽 기본 머리말·꼬리말만 포착한다. 검토는 보통에서 굵게로 바뀌는 상태를 제공한다. 승인 소비 시 활성 탭, 편집기·문서 소유권, 리비전, 페이지·캐럿, 정의 슬롯, 원문 및 저장 굵기를 다시 확인한다. 다른 슬롯이나 구역으로 대상을 다시 찾지 않는다. 같은 정의를 사용하는 뒤 쪽에도 글자 모양이 반영되며, 다른 정의는 보존한다. 혼합 저장 글자 모양, 여러 문단, 여러 렌더 줄, 홀짝 전용 슬롯은 거절한다.

## 재현

Windows GNU Rust 1.93.1, 고정 엔진과 기존 오프라인 캐시를 사용한다. 시험 프로세스에는 폐기용 `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `TEMP`, `TMP`를 지정한다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/g124/target --lib
```

Cargo가 보고한 앱 및 래퍼 실행 파일에 각각 `preview::agent_header_footer::tests:: --test-threads=1 --nocapture`와 `rhwp::header_footer::tests:: --test-threads=1 --nocapture`를 전달한다.

## 결과

Preview 3개 및 래퍼 12개 통과, 실패 0개. HWP·HWPX에서 머리말과 꼬리말을 각각 승인해 같은 정의를 쓰는 첫째·둘째 쪽 글줄의 굵기만 변경했다. 글꼴·크기·기울임·밑줄, 같은 쪽의 다른 슬롯, 별도 정의를 둔 셋째 쪽은 비교에서 일치했다. 같은 형식의 새 사본을 열어 둘째 쪽의 원문과 저장 굵기를 확인했다. 원본 파일 바이트를 보존했고 Undo 한 번으로 세 쪽의 레이아웃을 복구했다.

내부 경계에서 취소와 다른 활성 탭 ID, 같은 바이트의 다른 편집기, 쪽 이동, 실제 리비전 변경, 홀수 슬롯을 검사했다. 래퍼는 혼합 글자 모양과 여러 줄을 읽기·쓰기 양쪽에서 거절했고 같은 형식의 인코딩 바이트를 보존했다.

- `build/g124/a024-preview-test.log` SHA-256 `739afcdb2c5d8c05353426530efc5ca461870afd37465cef2f7a6bb958629cb2`
- `build/g124/a024-wrapper-test.log` SHA-256 `14393bc1c10e3c7c36c494d9a2a9a3da8a8e6e3eceb361e8b34d55c19947faae`

정규 AI 메뉴, 공급자 및 실제 Win32 탭 전환은 범위 밖이다. 전체 Cargo 검사는 미실행이다.
