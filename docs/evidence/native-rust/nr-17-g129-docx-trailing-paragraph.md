# NR-17 G129 DOCX 표 뒤 문단 보존

기준 `c7c4829ed9313adcd91ab85759911c0b0a52f1a3`. 표 앞·뒤의 일반 문단을 각각 선택적으로 허용한다. 표 바로 뒤에만 있는 문단은 표 삽입이 만든 후속 문단을 사용한다. 기존 단일 표 제한, 셀 구문, 손실 고지, 승인 SHA-256, 새 경로 저장과 병합 표 평탄화 계약을 유지한다.

같은 Windows GNU 표적 `native_docx_table_copy.exe --test-threads=1 --nocapture`로 표만, 문단–표, 표–문단, 문단–표–문단을 검사했다. 새 시료에서 표 소유자가 문단 0이며 문단 1이 `뒤😀`인지, 네 셀의 좌표와 텍스트 및 원본 바이트가 유지되는지 재열어 확인한다. 스위트는 승인 후 원본 변경, 기존 대상 거절, 병합 및 텍스트 전용도 대조한다.

Rust 1.93.1에서 앱 라이브러리와 지정 테스트만 직접 빌드하고 기존 `26b3b61d` 캐시를 사용했다. 엔진 패치는 동일하다. 캐시 래퍼와 현재 래퍼의 차이는 이번 DOCX 경로가 호출하지 않는 그림 캡션, 빈 구역 삭제, 중첩 셀 병합에 있다. 현재 래퍼 재링크, 전체 빌드, 설치본 UI는 미실행이다. [이전 캐시 검증](nr-17-g129-docx-leading-paragraph.md)

로그는 `build/g129-docx-trailing/{cached-externs,wrapper-difference,lib,test-build,test}.log`다. 일반 재현 명령은 준비된 Windows GNU 환경에서 `cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_docx_table_copy`다.
