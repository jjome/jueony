# NR-22 N034 · 연결 자료의 표 셀 원본 확인

기준은 f2734e6de57a2dc97aa5427df538c9be3c9c6331이다. 연결 HWP/HWPX 검색창의 원본 확인은 이미 색인에서 검증한 평면 최상위 셀 문단의 주소를 바인딩에 사용한다. 동일 파일 ID, SHA-256, 활성 업무와 리비전을 다시 검사한 바이트에서 해당 셀을 읽는다. 화면은 구역, 표 앵커·번호, 행·열, 셀 문단을 표시한다.

단순 본문과 평면 표를 각각 합성하고 두 형식으로 저장했다. Win32 대화상자의 실제 컨트롤을 생성하고 명령 처리기를 호출한다. 표의 두 셀에 같은 수치를 넣어 둘째 셀의 전체 문단과 행·열이 표시되는지 검사한다. 열 범위를 벗어난 좌표는 원본 바인딩으로 직접 요청해도 거절된다. 양형식에서 선택 전 변경, 동일 바이트로 경로 교체, 공유 잠금, 업무 전환 시 원본 확인을 거절하는지 검사한다.

래퍼의 별도 양형식 시험은 병합된 좌표, 보호된 셀과 중첩 표가 있는 셀의 주소를 직접 요청해도 원문을 내놓지 않는지 검증한다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native original_preview_tests -- --test-threads=1 --nocapture
    cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --lib protected_merged_and_nested_anchors -- --test-threads=1 --nocapture

물리 입력, 한글 2024, 외부 실행기, 자료 전송은 이 시험에서 실행하지 않는다.

Windows GNU Rust 1.93.1에서 준비 엔진 51a97fdb577378f1의 패치 254개를 대조했다. 고정 엔진 캐시를 사용해 현재 래퍼·앱 라이브러리 및 시험 하니스를 오프라인 빌드했다. 전체 앱 시험 바이너리는 기준의 document_menu.rs에 UserStyleShortcuts 및 ReadSelection이 모두 1637인 E0081로 빌드가 중단됐다. 현재 검색창·승인 모듈을 새 앱 라이브러리에 연결한 하니스에서는 실제 Win32 컨트롤을 실행했다.

- Windows 원본 확인 2건 통과. build/nr22-n034-cell-original/app.log SHA-256 A380D8B8142ABD52F2818E873049E9DDB89D6377D54CE694316B10532D19FCE9
- 래퍼 보호 검사 1건 통과. build/nr22-n034-cell-original/source.log SHA-256 B261B86E15F5D6037E2C1B14EE99ABC2A3C3EC3BAB93EBC4316EE794F3B76DB2
- 하니스 전체 결과와 해시. build/nr22-n034-cell-original/regression.log SHA-256 4CEF682FBD5AA3EC963F4F4BB054E1480646EC77C399921810DAA380E0A58198
