# NR-22 N034 · 선택 인용의 원본 문단 확인

기준은 fbd33d5a3342c93faef14d45bd8d5cd6a8c4b73c다. 연결된 HWP/HWPX의 본문 검색 결과를 고르면 선택 경로와 인용 지문을 대조하고 파일 ID를 묶는다. 원본 확인 단추는 그 바인딩을 다시 검증한 뒤 반환된 바이트만 메모리에서 연다. 검색창의 읽기 전용 영역을 원본 문단 보기로 전환하고 구역·문단 위치를 표시한다. 실패 시 같은 검색창에서 오류를 표시하며 새 파일을 열지 않는다. 원본 확인은 발췌 승인을 생성하지 않는다.

합성 Win32 대화상자의 실제 컨트롤과 명령 처리기를 사용했다. 양형식 모두 같은 숫자가 있는 둘째 문단이 표시됐다. 결과 조회 후 선택 전 바뀐 원문, 선택 후 동일 바이트의 별도 파일로 같은 경로 교체, 공유 잠금과 업무 전환이 차단됐다.

Windows GNU Rust 1.93.1에서 현재 검색·승인 모듈을 기존 로컬 통합 라이브러리에 연결했다. 합성 컨트롤 명령으로 실행했으며 클립보드는 하니스 범위 밖이다.

    build/nr22-n034-original-button/n034.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture

9건 통과. 로그 build/nr22-n034-original-button/native.log · SHA-256 D41815AD024710AFAFC660526384176A3CCFD1F19D7BBDB81FCD3B30C0EF8C16.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_original_button_keeps_the_selected_body_and_rejects_path_replacement -- --test-threads=1

파일 ID를 행 선택 때 묶으므로, 첫 행 선택 전 동일 바이트의 별도 파일 교체까지 구별하는 범위는 아니다. 별도 문서 탭과 캐럿 이동, XLSX·복합 표, 물리 입력, 전체 앱 재빌드와 모델 호출은 미검증이다.
