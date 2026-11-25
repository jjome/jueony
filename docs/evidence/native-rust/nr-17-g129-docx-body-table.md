# NR-17 G129 DOCX 본문–표–본문 순서 보존

기준 `5abb955ddf37886b3e08e9534f41f6907d3506b4`. 지원 입력을 일반 본문 문단 하나, 이미 지원하는 직사각 표 하나, 일반 본문 문단 하나 순으로 확대했다. 표의 기존 크기 및 셀 제한, 변환 손실 고지, 승인 SHA-256과 새 경로 저장 계약이 적용된다. 제품 창과 원본 엔진에 변경이 없다. [기존 단일 표와 실패 경계](nr-17-g129-docx-simple-table.md)

첫 검사에서 표 삽입이 표 뒤에 빈 문단을 자동 추가하는 것을 확인했다. 자동 생성된 문단을 뒤쪽 본문에 사용하도록 바꿨다. 재열기에서는 첫 본문이 문단 0, 표 소유자가 문단 1, 뒤 본문이 문단 2이며 네 셀의 좌표와 문자열, 빈 셀 및 원본 바이트를 확인한다. 동일 스위트에서 단일 표의 승인 지문 및 기존 대상 보호, 병합 표 평탄화, 일반 문단만 있는 DOCX도 대조한다.

기존 검증의 Windows GNU Rust 1.93.1과 `26b3b61d`의 읽기 전용 캐시로 현재 앱 라이브러리 및 `native_docx_table_copy` 테스트만 직접 컴파일했다. 두 기준의 래퍼·엔진 패치에는 차이가 없다. 실행 명령은 `native_docx_table_copy.exe --test-threads=1 --nocapture`다. 최초 결과는 `build/g129-docx-body-table/test.log`, 보정 후 결과는 `build/g129-docx-body-table/test-retry.log`에 있다.

일반 재현 명령은 `cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_docx_table_copy`다. 전체 스위트, 설치본 GUI, 실제 Word 문서 코퍼스는 실행하지 않았다.
