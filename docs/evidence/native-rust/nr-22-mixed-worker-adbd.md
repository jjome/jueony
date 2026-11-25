# NR-22 / N035 혼합 참고 자료 XLSX 작업자

기준은 `adbdcc5597590895b356261c4373383ec9d7a4c0`이다. 현재 업무의 같은 연결 폴더에서 선택한 HWP/HWPX와 XLSX의 수동 정확 문자열 검색이 같은 작업자를 사용한다. XLSX의 최초 파싱과 반복 조회, 변경된 파일 재추출은 작업자에서 수행한다. 성공한 XLSX 색인은 다음 검색에서 재사용한다. 취소는 파일 사이에 확인하므로 이미 시작한 한 통합 문서 파싱이 끝나야 할 수 있다.

작업자는 게시 직전에 기존 원본 읽기 핸들로 네이티브 문서와 통합 문서의 Windows 파일 ID와 SHA-256을 대조한다. UI는 기존 요청 세대와 업무·프로필 개정을 확인해 준비된 행을 표시하고 핸들을 해제한다. 게시 직전 같은 바이트의 다른 파일로 바뀌었으면 이전 인용을 게시하지 않는다. 선택 이후 원본 확인과 명시 승인에는 기존 재검증이 적용된다.

Windows GNU Rust 1.93.1과 256패치 준비 엔진의 기존 테스트 캐시에서 XLSX 12개를 사용했다. 각 워크북은 생성 셀 8,000개와 기본 셀을 담고 있으며 압축 파일 크기는 56,701바이트였다. 합성 HWPX 한 개를 작업자 검색에 함께 넣었다. 작업자 측 반복은 XLSX 색인을 재사용하고 HWPX 검색 상태를 새로 만들었다. 기존 동기 완료 경로가 호출하던 Office 조회를 같은 테스트 스레드에서 직접 실행한 시간은 78.9, 87.0, 72.2ms였고 최초 부착·색인은 1.329초였다. 이는 기존 동기 호출 비용의 표적 측정이며 설치본의 화면 멈춤 계측은 아니다.

| 질의 | 작업자 완료 | 예약 | 게시 직전 범위 검증 | 처리한 Win32 메시지 | 메시지 왕복 최대 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 첫 적중 | 1.502초 | 0.125ms | 0.552ms | 956 | 0.271ms |
| 무답 | 179.9ms | 0.124ms | 1.118ms | 111 | 0.110ms |
| 재검색 적중 | 193.4ms | 0.113ms | 0.580ms | 123 | 0.321ms |

파일 사이 취소, 게시 직전 열린 파일의 이름 변경 차단, 핸들 해제 후 이름 변경 성공, 동일 바이트 교체의 이전 색인 거절, 게시 전 업무 전환의 완료 거절을 합성 시험에서 확인했다. 메시지 측정은 Windows 스레드의 게시·회수이며 실제 설치본의 입력·렌더링 지연과는 별개다.

```powershell
cargo check --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --tests
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native mixed_excel_callback_cost_sample -- --nocapture --test-threads=1
cargo test --locked --offline --jobs 1 --manifest-path build/nr22-mixed-888b/Cargo.toml --target x86_64-pc-windows-gnu --test nr22_mixed -- --nocapture --test-threads=1
```

실제 실행한 좁은 하니스는 세 번째 명령이다. 전체 편집기를 링크하지 않고 참고 자료 모듈을 실행해 38건 통과, 0건 실패, PDF 추출기가 필요한 1건 제외를 확인했다. 네트워크와 공급자를 사용하지 않았다.
- build/nr22-mixed-888b/worker-tests-final.log SHA-256 804d96468a2dcfe04a0a0c143b3381b7722604c32746c6a6bfec80fa62748fa3
- build/nr22-mixed-888b/worker-check.log SHA-256 469d0be98449a9e7fd27a52d9c834ba6d737dd12c2cd2079158407724d715d01. Windows 타입 검사 종료 코드 0.

첫 하니스에는 범위 밖의 합성 DOCX 중복 검사가 한 건 포함됐다. 해당 검사와 PDF 코퍼스를 제외한 최종 재실행에서는 37건 통과, 0건 실패, 2건 필터링을 확인했다. 동기 XLSX 조회는 54.4~72.2ms, 작업자 예약은 0.100~0.119ms, 게시 전 범위 검증은 0.437~0.708ms였다. 첫 검색은 1.324초였고 대기 중 Win32 메시지 862개가 처리됐다. 반복 검색까지 포함한 메시지 왕복 최대는 0.130ms였다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path build/nr22-mixed-888b/Cargo.toml --target x86_64-pc-windows-gnu --test nr22_mixed -- --nocapture --test-threads=1 --skip office_batch_rejects_duplicate_sources_and_duplicate_approved_citations --skip office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits
```
- build/nr22-mixed-888b/worker-xlsx-only.log SHA-256 ae34e3e84f91807a2c396554b674634de3f4af30bc52e07cde8e7115c294e0a3
