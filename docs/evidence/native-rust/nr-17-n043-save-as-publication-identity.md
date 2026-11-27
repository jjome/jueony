# NR-17 N043 새 이름 저장의 게시 확인

기준 `f970732cf455f4dff9fda136402b41b08ee729aa`.

| 경계 | 기존 실행 근거와 현재 한계 |
| --- | --- |
| 실제 Shell 취소 | `native_current_file_session_preserves_failed_saves_and_rebinds_both_formats`가 HWP/HWPX 메뉴 취소의 대상 미생성과 dirty 유지, 선택 뒤 대상 선점 거절, 이후 정상 사본을 검증했다. |
| 저장 전 원본 변경과 staging 정리 | 기존 Windows 저장소 시험은 원본 ID 또는 내용 변경을 거절하고, staging 중 부분 쓰기·교체 실패의 임시 파일 정리를 확인했다. 일반 저장의 최종 경로 fingerprint 검사와 `persist` 사이에는 조건부 파일 ID 교체가 없다. 검사 반환 뒤·게시 이전의 교체를 안전하게 거절한다는 실행 근거는 없다. Shell 선택 직후 경합은 이 간격과 별개다. |
| 게시 뒤 readback 불확실 | Windows 저장소에서 쓰기 공유 충돌 및 동일 바이트의 다른 파일 ID를 거절했다. 39차 `n032_bound_save_retry_reports_unknown_in_native_hwnd`가 두 형식의 일반 저장 오류창과 동일 바인딩 재저장 거절을 확인했다. |

이번 독립 HWND 표적은 실제 다른 이름 저장 선택 직후가 아니라 게시가 성공한 직후에 기존 readback seam을 사용한다. 새 대상에 올라간 합성 파일을 같은 디렉터리 안의 별도 경로로 옮긴 뒤 동일 바이트의 새 파일을 대상 이름에 만든다. HWP/HWPX에서 소유 오류창의 결과 확인 불가 문구, 원래 탭·원본·미저장 개정 유지, 새 대상 보존, 명시 재열기, 같은 대상으로 재저장 거절 및 임시 파일 정리를 한 흐름에서 단언한다.

격리 앱 실행기에서 `--exact window::window_tabs_test::window_protected_open_test::n043_save_as_rejects_same_bytes_when_published_target_identity_changes --nocapture --test-threads=1`. 기존 `native-isolated-desktop-tests` 기능과 폐기 TEMP의 합성 파일만 사용한다. 이번 작업에서는 diff 검사만 수행했다. 새 Windows 컴파일 및 실행은 통합 슬롯에 남아 있다.
