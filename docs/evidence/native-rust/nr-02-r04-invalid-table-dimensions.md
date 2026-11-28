# NR-02 R04 표 크기의 공개 입력 오류

`Jueony::insert_table`과 `Jueony::insert_table_with_width`의 잘못된 행·열 수가 지원 범위 오류로 보고됐다. 어댑터에서 래퍼의 `InvalidTableSize`를 기존 공개 오류 `InvalidRange`로 변환한다. 지원되지 않는 내용은 `Unsupported`, 실행 또는 복구 실패는 `EngineFailure`를 유지한다.

정규 259 `41f7050456583572`와 동결 `5845444c6855492b98cb4e0bad20de2374da1b1d`의 Windows GNU locked/offline/jobs 1에서 `native_table_flow`의 `r04_invalid_table_dimensions_are_invalid_range_in_both_formats`는 실제 1건, 종료 0이었다. 합성 HWP·HWPX에서 두 진입점에 행 0, 열 0, 열 257을 넣어 확인했다. 실패 전후 저장 바이트와 Undo 상태가 유지됐으며 올바른 1×1은 삽입 후 단일 Undo가 됐다.

봉인 EXE SHA-256 `7bd583615318aeb1a9e13bd9b742f2204d7fdb2a291c39ec20251185b7e4096a`. 원시 `build/nr26/preserved-batch119-r04`의 `results.json` SHA-256 `2ee0e4389807abb2fd8410674a9bb69b5bd7a77138cb168f6a5598d36b0d4bed`. 표 레이아웃 감사가 내부 경계로 전달하는 래퍼 투영 타입의 분리와 다른 명령별 검수는 남아 있다.
