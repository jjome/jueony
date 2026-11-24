# NR-22 R07 — 참고 자료 선택 준비 경계

기준 `4da304fdde12b57c26363e1d490f3ef8b18be66f`에서 Window의 자료 선택 준비를 `reference_source`로 분리했다. Window에는 활성 프로필이나 폐기 테스트 프로필을 고르는 코드가 남는다. 새 모듈이 명시 디렉터리에서 업무 저장소를 열고 설정된 선택형 PDF 추출기를 준비한다. 자료 선택 창에는 기존 연결 폴더 읽기 포트와 기존 임시 파일 선택 창을 전달한다. 선택 창에서 유지한 저장소가 인용과 함께 승인 단계로 이어진다.

새 모듈은 경로를 열거하거나 문서 본문을 직접 읽지 않는다. 기존 선택 창이 명시 선택한 파일만 기존 연결 폴더와 임시 자료 경계로 읽는다. 정확 문자열, 질문 순위, 세션 캐시와 원문 SHA 검사는 기존 모듈에 있다. 제품 송신 DTO와 검토 절차에는 변경이 없다.

## 재현

고정 엔진, Windows GNU Rust 1.93.1, 오프라인 캐시 및 폐기 프로필을 사용한다. PDF 표적에는 기존 SHA-256 검증 도구 `pdftotext.exe`의 로컬 절대 경로를 `JUEONY_PDFTOTEXT`로 지정한다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --test native_rag_corpus `
  -- --nocapture --test-threads=1

cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests `
  reference_selection_preparation -- --nocapture --test-threads=1
```

## 실행 결과

고정 엔진의 기존 준비 지문 253개를 대조하고 기준에 필요한 캐시 페이지 트리 패치를 워크트리 복사본에 적용했다. Windows GNU Rust 1.93.1과 캐시 의존성으로 표적을 빌드했다. 코퍼스 6개, 앱 8개, PDF 캐시 1개로 총 15개가 통과했다. 질문 순위 Top 1 14/18, 최신 판본 4/4, 이전 판본 3/3, 무답 오탐 0/4였다.

새 모듈 검사는 명시 프로필 전달, 승인에 이어지는 저장소, 공백 질의 거절, 일치 없는 질의, 채팅 전환, 취소와 잘못된 추출기 경로를 확인했다. 연결 자료는 선택한 파일만 읽었다. HWP/HWPX의 동일 SHA 인용 세대를 유지하고 변경·삭제·손상·복구를 확인했다. PDF는 SHA가 같으면 존재하지 않는 추출기 경로로도 갱신을 건너뛰었고, 원문 변경 시 로컬 Poppler에서 색인을 교체했다. 이 시험에서는 처리량이나 추출 호출 총합을 별도로 계측하지 않았다. 혼합 Office, 임시 첨부, N037 인용 데이터 및 N045 정책은 격리 Win32·합성 루프백으로 확인했다. 외부 서비스나 실제 사용자 파일은 사용하지 않았다.

| 로그 (`build/nr22-r07`) | SHA-256 |
| --- | --- |
| `corpus-run.log` | `7cdf7f418503b8ce3bb93bb9baca6d8be481230b97ea2d6c0906665e6c133f41` |
| `reference_selection_preparation.log` | `81b2c7c15a869d90191cf62ff8eee13aaf888955431943b91ec8b0507b96adc7` |
| `linked_native_refresh_withdraws_and_restores_in_selection_order.log` | `aed2f3e1add4042b6510b9c91e009965b74abdf4a55740a7ae897ebc309b4228` |
| `native_linked_reference_refresh_dispatch.log` | `f7f31ec4ffb146c166ccaeabec7165b091d4fef55c795ac1232a69dfa7d6c359` |
| `native_ranked_office_reference_dispatch.log` | `dd9cbd61dc20ed8cded79a3cc203be61e52b1e4ca0656888a723d4895dc49850` |
| `native_question_reference_dispatch.log` | `7af5e99aefa931b0625aacd778cb94248419fd2bff0bf7caa1fe65aaf7f1582a` |
| `native_reference_content_remains_data_under_institution_policy.log` | `bc5699856e3dcf1c35be639abb2fd5ea02df4a7aeab728aff9cdb11e833a6de9` |
| `native_institution_policy_guards_model_menu_dispatch.log` | `7f191d83ea6c29a228b6cb4c36cec4f4b004a5a3a445c68e910346767ea8cfbc` |
| `poppler-cache.log` | `a012af222febe20e9b3a05486fe5d08642c25b87325e700aedd8f7ccb5bcf923` |
