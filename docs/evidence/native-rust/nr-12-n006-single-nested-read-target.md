# N006 한 단계 중첩 표 읽기 대상

기준 001b8283. 미리보기의 현재 쪽에서 선택한 단일 셀 텍스트 캐럿을 읽기 대상으로 봉인한다. 부모 경로가 정확히 한 단계인 경우 기존 변환을 통해 루트 control, 부모 셀/list 문단과 차일드 control, 대상 셀 및 문단을 보존한다. 기존 nested_cell_text 해석기로 비병합·보호·제어 구조와 소유 경로의 유효성을 검사하고, UTF-8 캐럿 경계를 확인한다. 본문 표, 다단계 중첩, 범위/블록 선택은 이 포트에서 거절한다. 소비자는 활성 업무와 대화의 typed ID를 읽을 때마다 제공하며, 편집기 ID, 문서와 리비전, 쪽, 셀/부모 경로 또는 업무/대화가 바뀌면 거절한다. 읽기 전용이며 메뉴·모델 도구·수정 경로를 추가하지 않았다.

기존 합성 g132-nested-span.hwpx를 사용하는 n006_nested_read_rechecks_workspace_editor_and_cell 테스트를 기록했다. 왼쪽 셀 읽기, 업무/셀 변경과 동일 파일의 다른 편집기 거절, 원본 바이트를 확인하는 경로다. Git diff --check를 실행했다. 13 GB Windows 호스트의 여유 메모리가 관측 시 약 140–1057 MB에서 다시 약 404 MB로 내려갔다. 요청한 메모리 조건에 따라 Windows 컴파일과 표적 실행은 시작하지 않았다. 준비 엔진 14adbbf83c779371, 기존 Rust 1.93.1 GNU 오프라인 G098 하니스 재사용 시 build/rhwp-wrap/g098/build-a049-provider-pinned.ps1로 로컬 바이너리를 빌드하고 n006_nested_read_rechecks_workspace_editor_and_cell 필터를 실행할 수 있다. 새 후보의 런타임 결과와 업무 화면 통합은 미확인이다.

## 재개 검증

기준 001b8283과 최초 후보 7d31efb50d4310e853f5933eef175be552fda287에서 재개했다. 정식 준비 캐시의 sourceId 14adbbf83c779371, 패치 255개, 매니페스트 SHA-256 6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23을 확인했다. Windows Rust 1.93.1 오프라인으로 build/rhwp-wrap/g098/build-n006-nested-read.ps1를 사용했다. 첫 앱 테스트 컴파일에서 새 모듈을 기존 #[path]에 삽입한 등록 오류를 발견해 독립 경로로 수정했다. 래퍼·앱 라이브러리를 다시 빌드하지 않고 link-n006-nested-read.ps1로 테스트 바이너리만 컴파일했다.

n006-nested-read.exe n006_nested_read_rechecks_workspace_editor_and_cell --test-threads=1 --nocapture 1건 통과(n006-nested-read-final.log). 같은 루트와 부모 list 단계에서 각 자식 셀 주소가 구별됐으며, 실제 인메모리 편집 후 리비전, 다른 업무, 다른 셀, 동일 파일을 연 다른 편집기에서 기존 읽기 대상이 거절됐다. 원본 파일 바이트는 유지됐다. 실제 HWND·업무 화면 통합·모델은 이 표적 검사 범위 밖이다.
