# NR-22 단일 연결 파일 검색과 인용

기준 `3ad719079bd469a95eaefbeaea5759d79e984caa`. 현재 업무의 연결 HWP/HWPX는 기존 참고 자료 선택 창의 연결 폴더 목록 아래에 표시되고 한 파일씩 검색한다. 사용자 표시명, 기존 정확 문자열·질문 랭킹, 원문 좌표, 읽기 전용 미리보기 및 기존 인용 승인 화면을 사용한다. 연결 ID로 원본을 읽으며, 파일이 있는 폴더의 목록과 이웃 파일 읽기 권한은 부여하지 않는다.

각 검색은 새 색인 ID를 생성한다. 원본 확인과 인용 검토에서 현재 업무 개정, 연결 ID, 파일 ID 및 SHA-256을 검증한다. 창에서 원본 검증에 실패하면 해당 색인을 폐기한다. 승인 후에는 검증한 파일 핸들을 전송 데이터 생성까지 유지한다. Excel/PDF/Word 단일 파일 연결 검색은 후속 범위다. 이 첫 경로에서 단일 파일 검색은 동기식이다.

Windows GNU, Rust 1.93.1 및 기존 오프라인 의존성에서 네이티브 라이브러리와 편집기 `main.rs --test` 메타데이터 타입 검사가 통과했다. 로그는 `build/nr22-linked-file-search/result.log`다. 추가한 합성 HWP/HWPX 테스트는 내용 수정, 동일 경로 교체, 업무를 전환했다 돌아온 경우, 연결 해제, 원본 바이트를 확인한다. 엔진 표적과 설치 UI는 실행 대기다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_file_search_rejects_old_hits_on_edit_replacement_switch_and_detach -- --test-threads=1
```

## 실행 준비

합성 원본 HWP와 HWPX를 편집 전 버전에서 각각 저장하고, 그 뒤 편집본을 만든다. 편집 후 오래된 엔진 버전으로 다시 저장하는 상황을 피했다.

기존 256패치 Windows 엔진과 의존성으로 기준 래퍼 및 네이티브 라이브러리 rlib를 직렬 컴파일했다. 링크 직전 가용 메모리 1,636,244 KiB, 준비된 rlib를 사용하는 재시도 1,344,848 KiB, 약 50초 재확인 종료 시 967,800 KiB였다. 다른 링크와의 경합을 피하기 위해 2 GiB 아래에서 검색 하니스 링크를 진행하지 않았다. 따라서 양형식 실행 결과는 아직 없다. 준비된 rlib를 유지한 상태에서 `build/nr22-linked-file-search/link-target.ps1`은 승인·검색·클립보드 모듈만 포함하는 하니스를 링크하고 위 표적 한 건을 실행한다.

## Windows 양형식 표적 재개

`7724584dee79d81d6ff6412a673db2cb8c45c419`에서 준비된 rlib를 재사용했다. 링크 직전 가용 물리 메모리는 3,454,472 KiB였다. `link-target.ps1`은 전체 앱 링크 없이 좁은 하니스만 링크했다. 실제 HWP/HWPX 엔진과 현재 인용 계층을 사용하는 표적은 1건 통과, 0건 실패, 34건 필터링, 0.33초였다.

각 형식에서 원본 미리보기, 원본 내용 변경 후 이전 인용 거절, 동일 바이트의 다른 파일 교체 거절, 업무 전환·복귀 후 이전 인용 거절, 연결 해제 이후 승인 창 진입 거절 및 최종 원본 바이트 보존을 확인했다. `build/nr22-linked-file-search/test.log` SHA-256 `302b9d2c447dfabe10232a81f001d8fd7e47b5b95f1403fc124cf366fafb1892`. 설치 UI는 이번에도 실행하지 않았다.
