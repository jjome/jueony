# NR-17 G129 DOCX 단순 표의 HWPX 가져오기

기준은 `2bb4835e35dc967dd46975e2cc9a060a47b8b53a`이다. DOCX 본문이 단일 직사각 표인 경우 행·열·셀 텍스트를 보존한다. 지원 범위는 1–8행, 1–4열, 셀당 단일 일반 문단 및 최대 256자다. 표는 표준 너비로 만들며 Word 스타일과 조판 손실을 승인 창에 표시한다. 병합, 중첩, 셀 여러 문단, 기타 본문 블록 등에 대해서는 기존 평탄화 고지와 DOCX 텍스트 저장을 사용한다. 기존 탭·줄바꿈 입력 거절도 적용된다.

Windows GNU Rust 1.93.1에서 `26b3b61d` 검증 바이너리의 Cargo fingerprint에 기록된 의존성을 읽기 전용으로 재사용했다. 두 기준의 래퍼·패치 경로에 차이가 없고, 준비 매니페스트의 엔진 기준 및 패치 SHA-256 256개가 일치함을 확인했다. `rustc --crate-type rlib`로 현재 앱 라이브러리를, `rustc --test`로 `native_docx_table_copy.rs`만 컴파일한 뒤 `native_docx_table_copy.exe --test-threads=1 --nocapture`를 실행했다. 로그는 `build/g129-docx-table/{engine,cached-externs,lib-retry,test-build,test}.log`에 있다. 첫 직접 컴파일은 호스트 의존성 검색 경로가 빠져 실패했다. 호스트와 대상 `release/deps`를 함께 지정한 재시도는 성공했다.

검사 두 건이 통과했다. 2×2 파일을 승인해 새 HWPX에 저장하고 경로에서 재열어 표 하나와 빈 셀·한글·보충 평면 문자를 포함한 네 셀의 좌표 및 값을 대조했다. 승인 후 원본 교체는 `SourceChanged`와 출력 미생성, 기존 대상은 `TargetExists`와 원본·대상 바이트 보존을 확인했다. 가로 병합 시료는 평탄화 고지를 반환했고 재열기에서 셀 문단 순서와 원본 바이트를 보존했다.

동일 검사는 준비된 일반 Windows GNU 환경에서 `cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_docx_table_copy`로 실행할 수 있다. 전체 Cargo 스위트, 새 설치본 UI, 다른 크기의 표, 실제 Word 문서는 이번 검사에서 실행하지 않았다.
