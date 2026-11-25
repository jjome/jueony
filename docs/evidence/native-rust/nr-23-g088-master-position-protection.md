# NR-23 G088 바탕쪽 위치 승인 후 업무 잠금

기준 `c52bc7f6601ace0baa4b2089d726d5725b9ea3f4`. 합성 HWP/HWPX를 업무 파일에 바인딩하는 회귀를 추가했다. 승인 후 파일 잠금은 기록 게시 콜백도 호출하지 않아야 한다. 잠금 해제 후 새 승인으로 기록을 저장하고, Undo로 위치를 복원한다. 저장 기록 재생 승인 후 상위 업무 폴더를 잠그면 원본, 활성 문서, 이력과 기존 기록 바이트를 보존해야 한다. 잠금 해제 후 새 승인으로 실행하고 다른 경로로 저장해 재열기 위치를 확인한다.

소스에서 기록은 `publish_recorded_edit`, 재생은 `record_optional_change`의 기존 `hold_edit_policy`를 사용하며 두 진입점에서 엔진 변경 전에 검사한다. 제품 경계 변경은 없다.

검수 산출물은 `build/rhwp-wrap/nr23-g088-protection`에 있다. `link.log`에서 가용 메모리 2GiB 제한으로 링크가 보류됐다. 캐시를 바꾼 `check-current.log`의 타입 검사는 기준 소스가 사용하는 문서 이력 API가 캐시에 없는 문제로 중단됐다. 기준과 일치하는 `jueony_document_history_gix` 캐시 및 링크 여유가 확보되면 독립 Windows 표적 `macro_store::tests::g088_master_position_recording_and_replay_recheck_workspace_protection`을 실행해야 한다.

후속 실행에서 17번 2e837f77 및 11ce96a4의 editor-native Cargo.lock과 이력 백엔드 트리가 기준과 동일함을 확인했다. 17번 nr17-pack 캐시의 generate·streaming-input 지원 Gitoxide로 기준의 이력 백엔드 rlib만 전용 디렉터리에 컴파일했다. run-current.ps1로 독립 Windows 라이브러리 테스트를 링크하고 해당 표적을 --exact --test-threads=1 --nocapture로 실행했다. 두 형식이 포함된 표적 1개 통과, 실패 0개, 0.26초. Win32 모달은 미실행이다.
run.log SHA-256은 a27734e3c8fd6b1ff45cc8b36ac5bc0faefe8588ea768aadf572fb0b75fec20f.
