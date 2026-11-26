# NR-12 N009 Agent 저장 합계 갱신

기준 `87ef66bd6148b0e3a7286118d2de3278d6842d11`. 메뉴 1845는 저장된 합계의 바로 오른쪽 셀을 선택한 경우에 현재 HWPX 한 쪽 본문 표의 기존 SUM 한 개를 갱신한다. 기존 수동 계산 창과 같은 대상·승인 포트를 사용한다. 기존 포트가 허용하는 정방향 SUM 참조, 필드 ID·저장 명령·표시 형식을 보존한다. 지원 범위 밖의 HWP, 의존 수식이 함께 변경되는 경우와 결과가 같은 경우에는 요청을 만들지 않는다.

편집 확인은 갱신 셀 주소와 원래 SUM 식·참조 및 변경 전후 표시값을 로컬에 표시한다. 전송 동의 후 모델은 고정 지시와 단일 슬롯 0의 `refresh_stored_sum`만 받는다. 업무 및 리비전, 탭·선택·원본 파일 신원, 보호와 TSF 변경은 발송 직전·응답 수신·대기 중인 적용에서 기존 표 채우기와 같은 경계로 확인한다.

승인 뒤 기존 저장식 검증기가 같은 형식의 사본에서 동일 필드와 결과를 확인한다. 사본만 갱신·저장·재열어 표시 형식, 식·필드 ID, 재계산 결과와 전체 조판을 대조한다. 본문에 적용할 때도 기존 원자 편집의 비대상 모델·자원·표 격자 검증을 사용한다.

## 재현

Windows GNU Rust 1.93.1·LLVM-MinGW, 준비 엔진 `2d33cc40da36477e` 256패치, 전용 오프라인 캐시와 폐기 프로필을 사용한다.

```powershell
cargo test --release --offline --locked -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu `
    --target-dir build/n010/target --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --no-run
```

생성된 시험 실행 파일에 `--test-threads=1 --nocapture`와 아래 필터를 각각 지정한다. 메뉴 ID 필터를 제외한 모든 필터에는 `--ignored`도 사용한다.

- `native_openai_n009_stored_sum_refresh_uses_a_local_plan`
- `native_g122_calculation_menu_formats_and_late_source_guard`
- `native_openai_n010_formula_fill_preserves_the_local_plan`
- `native_table_overflow_keeps_calculation_and_formula_dialogs_open`
- `win32_menu_ids_match_only_genuine_menu_commands`

## 실행 결과

최종 단일 링크 시작 시 가용 메모리는 4,182 MiB였다. N009 격리 Windows 시험에서 HWPX 17개와 HWP 안전 거절 1개 시나리오가 통과했다. HWPX B1의 저장식 =SUM(A1:A2)를 그대로 유지하며 6.00에서 42.00으로 갱신했다. 새 파일로 저장·재열어 수식·두 자리 표시, A1 및 A2와 C1·C3의 내용, 원본 바이트 보존을 확인했다. 편집 리비전 1 증가, 한 번 Undo와 Redo를 확인했다. HWP의 같은 저장식, 의존 수식과 잘못된 선택·읽기 전용·전송 취소는 루프백 접속 전에 차단됐다. 위조·중복 응답 및 편집 취소, 늦은 선택·탭·원본 교체·업무/리비전·보호·TSF 잠금에서도 시험 대상 원본과 Undo를 보존했다.

같은 바이너리로 1837의 42개 시나리오, 수동 저장 SUM·표 넘침, G122 수동 계산과 메뉴 ID를 확인했다. 최종 표적 총 5건 통과. 초기 시료의 일반 계산값을 실제 저장 SUM 필드로 바꿨고, 늦은 선택 시험은 아래 방향키 대신 다른 셀 클릭과 포커스 확인으로 바로잡았다. 정규 설치 키트, 운영 모델, 전체 Cargo 및 R10 통합 시험 실행은 미실행이다.

원본 로그는 이 작업트리의 build/n010에 있다.

| 원본 로그 | SHA-256 |
| --- | --- |
| stored-sum-binary.log | 43ae086bd21977f7c7085ec4c6a1a2018f48235fd7086ccaa96bd4679d82fe8b |
| stored-sum-build.log | 29a6fc30f3cc2211237139ad5b5e8c53430a4af5dc6af9e9411f3cd42ac01471 |
| stored-sum-memory.log | 5ec8fee29ae13fc9bdfbace107e519f92bd8f8dc77e93d29db8b9912fe671aa4 |
| stored-sum-native_g122_calculation_menu_formats_and_late_source_guard.log | 83b198a156f3aec0ad0f50f58261244ab2e0d9267f304c38d970e2d383effe73 |
| stored-sum-native_openai_n009_stored_sum_refresh_uses_a_local_plan.log | 222ba9ed4f9102698dbf4684e0b34840acb0099c1671df00210f9810466429a1 |
| stored-sum-native_openai_n010_formula_fill_preserves_the_local_plan.log | 4721af492b9a3bb1ae3c2287cf7c5030a96cb5f38869823f35bf92d5f8f6d51a |
| stored-sum-native_table_overflow_keeps_calculation_and_formula_dialogs_open.log | eabc0434f1921f742c200cfed5e47d652eee5e9646b017eb0d84e3674c5bd6fb |
| stored-sum-win32_menu_ids_match_only_genuine_menu_commands.log | 8a38291771ceeb104f8c529a0b8fa3afe561d21c5caff7cfb1b9e10b234e5cca |

최종 시험 실행 파일 SHA-256은 2dc6ad3e69728784d345ccc875da4fae7d8fd28271513af7401cee2023af70a7 이다.
