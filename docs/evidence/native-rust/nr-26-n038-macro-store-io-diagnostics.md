# N038 MacroStore 단계별 I/O 진단

기준 `1ec655b5eb0bbff63b1ec49052491da7d5ec465d`. 1838b81b 설치 검증의 일반 I/O 문구로는 어느 저장 단계가 실패했는지 확인할 수 없었다. [설치 검증](nr-26-1838b81b-installed-n038-simple-row.md)

실제 I/O 오류를 반환할 때만 stderr에 `macro-store: <단계> kind=<io::ErrorKind> os=<raw_os_error>`를 한 줄 출력한다. 기록 경로에서 디렉터리, 잠금, 스냅샷, 임시 파일 생성·쓰기·동기화·이동·읽기, 최종 게시를 구분한다. 게시 안의 tempfile 속성 정규화와 이름 변경은 같은 `publish`에 속한다. `Busy`, 스냅샷 충돌 및 기타 비 I/O 오류는 이 진단을 남기지 않는다. 오류의 표시 문자열이나 경로·업무·문서·레시피 값은 출력하지 않는다. stderr 쓰기 실패는 무시하고 기존 오류를 그대로 반환한다. API, 사용자 안내, 저장 순서 및 G088 롤백 경로는 그대로다.

Windows GNU Rust 1.93.1에서 `macro_store_diagnostic.rs`만 모듈로 포함한 독립 `rustc --edition=2024 --target x86_64-pc-windows-gnu --test` 실행은 2건 통과했다. 합성 Win32 5 및 메시지가 있는 표준 I/O 오류에서 로그의 정확한 필드를 검사했다. 작업트리 아래 합성 파일을 공유 금지로 열어 실제 Win32 32를 만들고 `macro-store: lock kind=Uncategorized os=Some(32)`와 오류 코드 보존을 확인했다. 재현은 빈 작업트리 스크래치에 진단 소스를 복사하고 `mod macro_store_diagnostic;`를 담은 테스트 루트를 직접 컴파일한 뒤 `TEMP`·`TMP`를 같은 격리 경로로 지정해 `--nocapture --test-threads=1`로 실행한다. 로그는 `build/n038-store-io-diagnostics/{build,test}.log`에 있다.

MacroStore 전체 테스트 및 G088 제품 롤백은 새로 링크하거나 실행하지 않았다. 최초 설치 실패 단계는 다음 정규 설치에서 같은 폐기 시료의 stderr로 판별한다. 공용 빌드 캐시나 OS 설정은 사용·변경하지 않았다.
