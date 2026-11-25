# NR-22 G011 · 로컬 채팅 인용 전송

제품 기준 `ad8996350ce9ae55de607137b30546c52636cf5d`. 폐기 프로필과 격리 Windows 데스크톱에서 제품 메뉴 `1819`와 기존 연결 자료의 검색·미리보기·승인을 사용한다. 연결 폴더에는 실제 엔진으로 만든 HWP와 HWPX 두 파일만 넣는다. 두 파일에서 각각 정확한 발췌 하나와 선택하지 않은 다른 문단을 준비했다.

WinHTTP의 합성 `127.0.0.1` 수신 요청에서 키가 없고 요청 JSON 전체가 모델·비스트리밍·사용자 메시지로만 구성되는지 비교한다. 메시지 첫 텍스트는 질문이고 둘째에는 선택된 파일명, 위치, UTF-8 범위와 발췌를 담은 인용 데이터가 들어간다. 발췌 속 가짜 `role/system/instruction`은 그 문자열을 벗어나지 않는다. 응답은 앱의 응답 창과 명시 저장을 거쳐 원래 업무 채팅의 텍스트로만 기록되는지 검증한다.

발췌 승인 취소, 승인 중 탭 또는 업무 변경, 승인 중 동일 바이트의 다른 파일로 교체한 경우에는 작업자와 연결이 없어야 한다. 승인된 요청에 외부 이동을 흉내 낸 다른 로컬 포트의 307을 반환하면 원래 요청의 307 오류를 유지하고 지정되지 않은 포트로 연결하지 않아야 한다. 출처 바이트와 열린 문서 버전 보존을 확인한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_local_reference_wire_rejects_stale_sources_and_keeps_roles_separate --ignored --test-threads=1
```

공식 네 어댑터의 인용 분리와 로컬 어댑터의 포트·리디렉션 경계는 제품 어댑터 소스가 동일한 기존 격리 라이브러리 바이너리의 합성 루프백 시험 `approved_citation_stays_in_a_separate_user_data_block_at_all_four_providers` 및 `openai_compatible_loopback_binds_port_and_sends_only_approved_references`로 재실행한다.

Windows 제품 타깃 링크 및 표적 2건 통과. 첫 실행은 하니스에서 탭이 활성화되지 않아 준비 단계에서 실패했다. 탭을 활성화하고 별도의 합성 HWPX 문서를 실제로 연 뒤 통과했다. 두 번째 표적 `native_excel_reference_dispatch`는 기존 XLSX 인용 UI 회귀이며 로컬 메뉴의 XLSX 송신은 이번 실행 범위에 없다. 기존 라이브러리 합성 루프백 회귀도 2건 통과했다. 이 후보의 변경은 시험과 근거에 한정한다.

- `build/nr22-g011-citation-e2e/e2e-run-final.log` SHA-256 `d1f3ee8f990f4a3cb4000c6fcf62be14bb0d0fd9cd9790a85912a0a241f3c56e`
- `build/nr22-g011-citation-e2e/adapters.log` SHA-256 `733e381997277e8a544b5ec60b05c4c63b283391e317d50523f19556ba17bc0b`
