# N006 Win32 명령 1700 재검증

기준 87e666c8e7d408fb15c926f63af4493b3aa39da8. 기존 읽기 동작을 유지하고 테스트에 폐기용 업무 경로만 주입했다. 격리 HWND에서 렌더된 셀의 좌표를 클라이언트 좌표로 변환하여 WM_LBUTTONDOWN/UP, 이어 공용 WM_COMMAND 1700을 보냈다. 확인창 Static 컨트롤의 부모 셀·부모 문단·선택 셀·읽기 전용 문구와 결과의 실제 셀 텍스트를 검사했다. HWPX에서 취소 및 승인, 모달 중 합성 업무 전환, 모달 중 실제 인메모리 셀 편집으로 인한 리비전 변경을 확인했다. 취소와 변경 뒤 결과가 표시되지 않았으며 원본 파일 바이트는 같았다.

합성 HWP 변환본은 중첩 셀 선택 뒤 명령이 확인창 또는 결과 없이 반환했으며 문서와 바이트가 유지됐다. 해당 입력의 성공 읽기나 구체적인 무응답 원인은 확인하지 못했다. 초기 양성 가정 및 구체적인 안내문 검사 실패는 n006-dispatch-first-run.log와 n006-dispatch-hwp-notice-probe.log에 남겼다.

정식 255패치 준비 엔진 14adbbf83c779371 캐시와 Windows GNU Rust 1.93.1을 사용했다. build/rhwp-wrap/g098/build-n006-dispatch.ps1로 라이브러리를 빌드했다. 기준의 PDF 출력 의존성을 link-n006-dispatch.ps1의 바이너리 extern 목록에 추가하고 이미 빌드한 라이브러리를 재사용했다. 폐기용 프로필에서 n006-dispatch.exe native_n006_nested_cell_read n006_nested_read_rechecks_workspace_editor_and_cell --test-threads=1 --nocapture 2건 통과(n006-dispatch-final.log). 외부 모델·편집 명령·전체 빌드는 이 범위 밖이다.
