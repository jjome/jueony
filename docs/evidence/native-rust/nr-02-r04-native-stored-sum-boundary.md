# R04 저장 SUM의 네이티브 어댑터 경계

공개 `StoredSumApproval`의 네이티브 주소·승인 API를 유지하고 엔진 승인값, 셀 주소 변환, 오류 매핑을 `adapters/rhwp_wrap.rs`에 모았다. `Debug`에는 공개 조회값만 표시한다. 적용 시 HWP/HWPX의 원본 결속 확인과 문서 이력·실패 보존 규칙을 유지했다.

정규 259 `41f7050456583572`의 Windows GNU 잠금·오프라인 빌드에서 각각 실제 1건, 종료 0이었다.

| 라이브러리 표적 | 확인 결과 |
| --- | --- |
| `n009_formula_read_compares_cells_and_rejects_unsupported_targets` | 지원하는 셀과 거절 대상의 네이티브 조회 결과, 공개 승인 디버그 출력의 엔진 상세 비노출을 확인했다. |
| `n009_hwpx_stored_sum_approval_rejects_same_byte_source_replacement` | 승인한 HWPX 원본의 신원이 같은 바이트의 다른 파일로 바뀌면 적용을 거절했다. |
| `n009_hwp_same_width_refuses_refresh_with_or_without_a_current_file_binding` | 같은 폭 HWP의 갱신을 현재 원본 결속 유무와 무관하게 거절했다. |

기준 `869a190166a7507b651c784e0ecea0e36dace5ab`, 후보 패치 SHA-256 `2b39069be1fabb5f92adea719ad75f310155820ae32d8587bd44d9161a659223`. 봉인 EXE SHA-256 `dd7c42a8339bb0e1177114e9c92b30d26e4e1992aaea29df3087a7536ad1fd09`, `actual/results.json` SHA-256 `1c981cd1fd106fc0091603224d0ae4e2ae98c09a61c1d959e4af5c9d6bd99c6d`. 검증 소스 5개에 이미 반영한 A021의 두 파일 변경을 별도로 적용해 통합 사본을 대조했다. 원시는 격리 `build/nr26/batch125-r04-sum/r04`에 있다.

별도로 정규 260 `ed7cf5317d29dd09`에 `Test-NativePreparedEngine.ps1`을 사용했다. 준비 소스 2,118개의 파일별 지문과 260개 패치 목록이 일치했고, Windows 잠금 Cargo 의존 경로에서 편집기와 rhwp 사이의 로컬 래퍼를 대조했다. 전체 R04 공개·내부 타입 감사와 N009 수식 일반화는 후속 범위다. [정규 260 준비 지문](nr-14-a021-scoped-review-save.md)

같은 정규 매니페스트를 입력으로 `scripts/test-native-prepared-engine.ps1`의 폐기 모형도 종료 0이었다. 정상 래퍼, 예상한 패치·파일 불일치, 별칭을 통한 직접·간접 의존 경로, Windows 전용 검사와 전체 대상 검사를 25개 조건에서 대조했다. 원시 `build/nr26/b124-preflight/engine260-audit-ca6129aba7b8412292f71441523ca091.log` SHA-256 `417145431671cb7b60887c1e27aeeb881cebc9763d99974fd80929cb612b899f`.
