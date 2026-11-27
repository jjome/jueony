# NR-12 N009 HWP 저장 SUM 공개 갱신의 원시 비교 관문

기준 `43c0ded8778a0788acb7124813d6b2339dc9e62c`. 51차의 합성 원시 레코드 시험은 대상 필드의 메타데이터와 시작·종료 슬롯을 확인했다. 이번 표적은 바뀔 두 바이트 이외의 섹션과 나머지 CFB 스트림을 비교한다.

대상은 한 쪽의 일반 평면 2×3 표, B1의 유일한 `=SUM(A1:A2)` 필드다. A1은 1이고 A2는 2에서 8로 바꾼 뒤 같은 형식으로 저장한다. 저장된 값 3을 유지한 원본에서 동형식 무편집 사본을 대조한다. 갱신 사본에는 명령의 캐시값과 PARA_TEXT의 표시값이 각각 3에서 9로 바뀌어야 한다. 기존 필드 슬롯·레코드 검사로 위치를 확인하고, 출현이 유일한 명령과 종료 마커 앞의 값만 대조 기준에서 치환한다. 전체 압축 해제 Section0의 나머지 바이트 및 다른 모든 CFB 스트림의 경로와 원시 내용은 정확히 같아야 한다. 차이가 나면 스트림 이름과 첫 바이트 위치를 기록한다. 다른 필드·원시 레코드·속성·미리보기 스트림에 예외를 두지 않았다.

기존 회귀의 HWP 공개 갱신 거절, 잘못된 명령 거절, 이웃 셀·쪽 격자·체크포인트 복원 및 HWPX 경로를 유지한다. 정규 승인 경로를 열려면 이 시험의 실행 결과와 함께 원래 파일의 CFB 스트림을 승인 대상 파일 신원에 결속해야 한다. 현재 래퍼의 `EngineDocument::open`은 파싱한 모델과 형식을 보유하고, 갱신 미리보기는 현재 모델에서 직렬화한 바이트를 연다. 그 직렬화본을 원본의 전체 원시 스트림으로 취급하면 최초 저장 과정에서 잃은 기록을 비교할 수 없다. 기존 HWPX의 로컬 승인·동형식 사전 검사·Undo는 유지하고 HWP 제품 게이트도 그대로 둔다.

공식 257패치 `ccf528d99a449241`의 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`을 확인했다. Windows GNU 1.93.1 래퍼 `rustc --test --emit=metadata`는 종료 0이었다. 이번 후보의 실행·Win32·기존 작성기 HWP 검증은 미실행이다.

```powershell
& $wrapperTests --exact rhwp::table_formula_fill::stored_sum_probe::n009_hwp_sum_exact_same_width_candidate --include-ignored --nocapture --test-threads=1
& $wrapperTests --exact rhwp::table_formula_fill::stored_sum_probe::n009_refresh_stored_sum_witness --nocapture --test-threads=1
```
