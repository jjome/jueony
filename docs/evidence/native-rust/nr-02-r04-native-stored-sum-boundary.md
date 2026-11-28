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

## 147차 저장된 셀 보기의 어댑터 경계

현재 문서 개정의 셀 보기 조회는 `DocumentCellViewResolver`가 어댑터 내부에서 엔진 문서를 빌린다. 셀 좌표·캐럿 변환과 누름틀·미주 조회를 같은 경로에서 사용한다. 기존 `EngineCellViewResolver` 이름은 같은 공개 타입을 가리키며 보기 저장 형식은 계속 읽힌다.

정규 263 `1963b6163b2aa344`에서 누름틀의 양형식 소유·유니코드 범위와 오래된 개정 거절, 셀 미주의 재시작 및 정확한 파일 세대, HWP·HWPX 중첩 범위의 저장·재열기 표적 네 건이 실제 1건씩 실행되고 모두 종료 0이었다. 반영한 일곱 파일을 검증 소스와 대조했다.

| 원시 `build/nr26/preserved-batch147` | `actual/results.json` SHA-256 |
| --- | --- |
| `r04-field` | `a4127b6b141055c721b97be7859d97e59f07244030a104df6405dc638931e383` |
| `r04-endnote` | `df46cc068d57f237758fe232588ec2a93752b8cf4c9e3f548d3657ec55530cd5` |
| `r04-span` | `10d4eef84f2f9c86310d3087ecec94a72396d74afbe62214501bb1eec5806d5f` |
