# NR-23/R11 Native 업무 정의 이름 변경

기준 e87bc9c73, 선행 후보 2e4601bc8. 기존 업무 매크로 목록에서 정의를 선택하고 **이름 변경**을 누르면 기존 단일 줄 입력 창을 연다. 수락한 뒤 업무 리비전과 선택 정의를 다시 확인한다. 동일 이름은 변경 없이 완료한다. 새 이름은 기존 이름 검증을 사용한다.

업무별 정의 저장 잠금 아래에서 다른 업무 소유, 오래된 정의 및 대상 이름 충돌을 거절한다. 두 저장 파일을 동시에 바꿔야 하는 이름 변경은 이 후보에서 허용하지 않는다. 기존 기록이나 두 줄 기록이 원래 이름 또는 대상 이름에 존재하면 기록 파일은 그대로 두고 변경을 거절한다. 기록 잠금은 정의 게시가 끝날 때까지 유지한다. 삭제 동작과 모든 기존 저장 포맷은 그대로다.

공식 257패치 ccf528d99a449241 오프라인 캐시를 읽기 전용으로 재사용했다. 변경 라이브러리와 소형 시험만 빌드 후 `r11-macro-rename.exe --exact r11_rename_definition_is_atomic_and_workspace_scoped --nocapture`를 실행했다. 종료 0, 1건 통과, 0건 실패. Windows 쓰기 차단은 실제 오류 5를 냈다. 차단 중 정의 바이트 보존, 잠금 해제 후 재시도, 다른 업무 동명 정의·이전 기록 보존, 동일 업무 이름 충돌·오래된 선택·두 이름의 일반 기록 충돌 거절을 확인했다. 로그는 `build/r11-cell-publication/rename-target.log`다.

HWND 후속 필터는 `--exact window::window_form_copy_test::native_workspace_macro_rename_is_scoped_and_confirmed --include-ignored --test-threads=1 --nocapture`다. 취소 및 정상 확인, 템플릿 값과 다른 업무 보존을 검사하도록 추가했다. 전체 앱 및 HWND는 이 후보에서 빌드하거나 실행하지 않았다.
