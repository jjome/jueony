# NR-17 G129 DOCX 표 앞 문단 보존

기준 `88a37aca6e1426014497c22d507e68677b3b223a`. 기존 분류에서는 표 홀로 또는 본문–표–본문만 허용해 한쪽에만 문단이 있으면 평탄화됐다. 지원 범위를 일반 문단 하나로 시작하고 지원 직사각 표 하나로 끝나는 문서까지 확대했다. 기존 빈 앵커로 표를 만들고 엔진이 생성하는 표 뒤 빈 문단을 유지한다. 표 뒤에만 문단이 있는 입력과 기타 미지원 표는 기존 평탄화 경로와 손실 고지를 유지한다.

Windows GNU Rust 1.93.1의 `native_docx_table_copy.exe --test-threads=1 --nocapture` 결과는 6건 통과다. 앞 문단이 `앞🙂`인 경우와 빈 경우 모두 재열기에서 문단 0, 표 소유자 1, 빈 문단 2가 유지됐고 네 셀의 열·행 및 문자열을 비교했다. 같은 사례에서 `SourceChanged`와 출력 미생성, `TargetExists`와 기존 출력 바이트 및 원본 보존을 확인했다. 기존 본문–표–본문, 단일 표, 병합, 텍스트 전용과 표 뒤 문단만 있는 평탄화도 검사했다.

엔진 준비 매니페스트의 기준 커밋 및 패치 해시 256개를 대조했다. 현재 앱 라이브러리와 지정 테스트만 직접 컴파일하면서 기존 `26b3b61d` 의존성을 재사용했다. 캐시에서 독립 rhwp 링크 아티팩트를 찾지 못해 현재 래퍼의 재링크는 실행하지 않았다. 캐시 래퍼와 현재 래퍼의 소스 차이는 이 경로에서 호출하지 않는 중첩 셀 병합 검사 한 곳이다. 로그는 `build/g129-docx-leading/{engine,wrapper-difference,cached-externs,lib,test-build,test}.log`에 있다.

일반 재현 명령은 준비 엔진이 있는 Windows GNU 환경의 `cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_docx_table_copy`다. 전체 Cargo 스위트와 설치본 GUI는 미실행이다.
