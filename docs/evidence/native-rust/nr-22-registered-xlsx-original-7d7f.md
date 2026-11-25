# NR-22 등록 XLSX의 읽기 전용 원본 확인

기준 `7d7f9b0d`. 등록 XLSX 검색 결과의 **원본 확인** 버튼이 기존 Excel 읽기 전용 표시를 사용한다. 제목에는 시트와 셀 주소를, 본문에는 추출한 셀 전체 값을 표시한다. 선택과 열기에서 프로필, 업무 개정, 연결 ID, 파일 ID 및 SHA-256을 대조한다. 기존 원본 패키지 검사가 매크로와 외부 연결을 거절하며 외부 앱은 실행하지 않는다.

기존 오프라인 256패치 의존성과 Rust 1.93.1로 Windows GNU 편집기 전체 테스트 크레이트의 메타데이터 타입 검사를 통과했다. 로그 `build/nr22-xlsx-original/result.log`. 가용 물리 메모리는 두 링크 시도에서 1,519,292 KiB와 2,038,844 KiB로 2 GiB 아래였다. 새 표적 링크와 실행은 보류했다.

기존 Win32 Excel 테스트는 폴더 연결 회귀를 유지하고 등록 XLSX를 추가한다. `현행!C10`의 전체 값, 미리보기 전후 동일 바이트 파일 교체 거절 및 연결 해제 후 미리보기 폐기를 확인하는 표적이다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native excel_original_button -- --test-threads=1
```

## Windows 읽기 전용 포트 실행

구현 `9f92100465533544a86e1d6d4d5017f25a623456`에서 기존 256패치 래퍼와 의존성을 사용해 현재 라이브러리와 작은 독립 하니스만 빌드했다. 링크 직전 가용 물리 메모리는 4,930,808 KiB였다. 합성 `ranked_fixture`를 실제 XLSX로 기록하고 `ExcelReference::attach_registered`, `find`, `bind_original`, `ExcelOriginal::open`을 실행했다. `현행!C10`의 전체 값 `열째 CITE-48000`, 동일 바이트 교체 상태의 확인 거절, 연결 해제 후 확인 거절과 원본 바이트 보존을 확인했다.

`build/nr22-xlsx-original-runtime/harness.exe registered_original_c10 --test-threads=1 --nocapture`는 1건 통과, 0건 실패, 0.08초였다. `test.log` SHA-256 `9a660a32d278f52e813b897fd4165ea3470b80d47847eeb23da14201407c6d73`. Win32 원본 확인 버튼과 설치 UI, 외부 앱은 이 실행에 포함되지 않았다.
