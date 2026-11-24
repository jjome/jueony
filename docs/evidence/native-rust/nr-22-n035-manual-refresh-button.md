# NR-22 N035 · 선택 파일 수동 새로고침

기준은 332ca5c72b38efdd9a3cacf24f6aefbd8fe7e6e5다. 연결 HWP/HWPX 검색 대화상자의 선택 파일 새로고침은 마지막 검색 방식을 재사용한다. 검색어를 수정하면 새로고침이 비활성화된다. 재검색 전에 기존 행·미리보기·선택 버튼을 초기화한다. 범위는 선택 파일 수로 표시하고, 검색에서 빠진 파일 수와 업무 범위 오류는 상태 줄에 보인다.

기존 활성 업무·폴더 범위와 원본 지문 재검사를 사용한다. 합성 시험에서 동일 바이트를 같은 경로에 다시 기록한 뒤 기존 인용이 유지됐다. 파일 수정·삭제·Windows 공유 잠금 및 파일 읽기 중 업무 전환 회귀도 통과했다. 공유 잠금은 파일 열기 시도가 실패하여 원문 바이트를 읽지 못하는 방식이다.

Windows GNU Rust 1.93.1로 현재 검색창·검색·승인 모듈을 고정 통합 라이브러리에 연결했다. n035.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture에서 8건 통과, 2.20초였다. 로그 build/nr22-n035-refresh-button/native.log 의 SHA-256은 CA3C66E9CE511775D95DD82A7E1E59E1A08D34B55E80703FC5D6E55AE5454B6D 이다. 최초 광역 실행은 이전 캐시에 XLSX 날짜 변환이 없어 해당 Office 검사 1건이 실패했으며, 최종 실행은 HWP/HWPX와 승인에 한정했다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n035-refresh-button/cargo-target --bin jueony-editor-native reference_selection_dialog::native::tests -- --test-threads=1 --nocapture

검색창 배선은 컴파일했다. 실제 버튼 입력, 최신 앱 전체 빌드, 실제 ACL 변경, 창 재활성화 및 상시 갱신은 미실행이다.
