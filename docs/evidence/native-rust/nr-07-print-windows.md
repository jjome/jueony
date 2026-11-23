# NR-07 Windows 선택 쪽 인쇄 검증

2026-11-23 · Windows x64 GNU

`Ctrl+P`는 Windows 인쇄 설정을 열고 인쇄를 확정한 경우에만 작업을 시작한다. 일부 쪽을 선택하면 해당 범위만 PDF로 만든다. 작업 스레드는 Windows PDF 렌더러에서 300 DPI로 한 쪽씩 변환해 원래 크기로 GDI 인쇄 큐에 제출한다. 큐 접수와 용지가 인쇄된 상태는 별도 결과다. [창 명령](../../../apps/editor-native/.dosa/window.md) · [인쇄 작업 흐름](../../../apps/editor-native/.dosa/print_workflow.md)

Windows 잠금 빌드에서 창 바이너리 검사 41개, 라이브러리 검사 22개와 문서 통합 검사들을 통과했다. 창 바이너리에는 GDI 메모리 DC 3개와 인쇄 설정 6개 검사가 포함됐다. WinRT PDF 래스터 2개는 별도 Windows 프로브에서 통과했다. 범위, 취소·적용, 장치 정보 보존, 비대칭 DPI와 실제 메모리 DC 픽셀 위치를 확인했다. 실제 Windows 파일 모달 검사도 통과했다. 물리 인쇄 작업은 제출하지 않았으며 실제 프린터 드라이버 대화상자의 선택·취소와 결과 검증은 남아 있다.

`build/rhwp-wrap/test-editor-print-window.log`의 SHA-256은 `b5386a6fbd2c1da650e8c23fa211099b1f80be99b958cc3df8a3d3b84a73a149`다. 격리된 `build/rhwp-wrap/print-workflow-probe/test-com.log`의 SHA-256은 `08cdc7d76562518edfb9893683063c43dc24fa52f6be9da32a52ad7a1a73545b`다.

별도 `build/rhwp-wrap/print-raster-probe/test-final.log`의 SHA-256은 `64c79f0650224883c9b9ebaee70652a8cb91dc81221ec7aeff97a7cc2e437301`다.
