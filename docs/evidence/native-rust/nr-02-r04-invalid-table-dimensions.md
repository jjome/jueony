# NR-02 R04 표 크기의 공개 입력 오류

`Jueony::insert_table`과 `Jueony::insert_table_with_width`의 잘못된 행·열 수가 지원 범위 오류로 보고됐다. 어댑터에서 래퍼의 `InvalidTableSize`를 기존 공개 오류 `InvalidRange`로 변환한다. 지원되지 않는 내용은 `Unsupported`, 실행 또는 복구 실패는 `EngineFailure`를 유지한다.

정규 259 `41f7050456583572`와 동결 `5845444c6855492b98cb4e0bad20de2374da1b1d`의 Windows GNU locked/offline/jobs 1에서 `native_table_flow`의 `r04_invalid_table_dimensions_are_invalid_range_in_both_formats`는 실제 1건, 종료 0이었다. 합성 HWP·HWPX에서 두 진입점에 행 0, 열 0, 열 257을 넣어 확인했다. 실패 전후 저장 바이트와 Undo 상태가 유지됐으며 올바른 1×1은 삽입 후 단일 Undo가 됐다.

봉인 EXE SHA-256 `7bd583615318aeb1a9e13bd9b742f2204d7fdb2a291c39ec20251185b7e4096a`. 원시 `build/nr26/preserved-batch119-r04`의 `results.json` SHA-256 `2ee0e4389807abb2fd8410674a9bb69b5bd7a77138cb168f6a5598d36b0d4bed`. 표 레이아웃 감사가 내부 경계로 전달하는 래퍼 투영 타입의 분리와 다른 명령별 검수는 남아 있다.

## 120차 표 레이아웃 감사의 네이티브 투영

표 감사가 사용하는 쪽·셀·중첩 소유자·텍스트 기하를 rhwp 어댑터에서 네이티브 문서 값으로 변환한다. `DocumentEngine`, 편집 서비스, Host와 Jueony가 새 내부 도메인 값을 사용한다. 기존 공개 감사 타입은 같은 경로로 노출하며, 좌표·대상 판정, 모호한 셀의 생략, 레이아웃 오류 변환을 보존한다.

정규 259와 동결 소스 `1d1f9eeec0b6ac821dc8f1172e703b6f0cba594e`의 Windows 라이브러리에서 `audit_location_resolves_nested_cell_in_both_native_formats`와 `g125_audit_matches_overflow_to_the_physical_page_and_table`를 각각 실제 1건 실행했다. 양형식 중첩 셀의 루트 문단·컨트롤·셀 위치와 현재 물리 쪽의 넘침 표 대조가 통과했고 두 종료 코드는 0이었다. 앱에 적용한 투영 변경 파일은 이 동결 소스와 일치했다.

원시 `build/nr26/preserved-batch120-r04-projection`. 봉인 EXE SHA-256 `ea015cee2be49c275de634d829a6ba3df7bd98185cbcd7d3248ef2bbdbcd093a`.
