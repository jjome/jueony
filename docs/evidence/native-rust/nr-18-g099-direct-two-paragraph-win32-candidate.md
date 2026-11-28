# G099 직속 두 문단 보는 메뉴의 검수 후보

정규 259와 120차 보정 래퍼의 직속 머리말/꼬리말 규칙을 사용한다. `EditHeader`·`EditFooter`의 단일 문단 편집이 구조를 지원하지 않을 때만 별도로 검증한 두 문단을 읽기 전용으로 공개한다. 기존 단일 문단의 저장 기록과 편집 경로는 유지한다. 새 선택 레코드는 머리말과 꼬리말별로 파일을 분리하며, 물리 쪽·문서 소유 주소·두 서식 지문·물리 파일 세대·업무와 파일 내용으로 제한한다. 창은 늦은 탭/리비전/소유 및 파일·업무 재검증 전에는 레코드를 게시하지 않는다. 이 보기에서는 기존 본문 선택을 이동하지 않으며 본문 복귀 위치를 별도로 저장하지 않는다.

## 실행 순서

기존 정규 259를 준비한 격리 작업트리에서 빈 합성 fixture 폴더를 지정한다. 첫 표적은 파일을 배타적으로 작성한다.

```powershell
$env:JUEONY_G099_EXPORT_TWO_PARAGRAPH_FIXTURES = $fixtureDirectory
cargo test --locked --offline -j 1 --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::header_footer_view::tests::g099_direct_two_paragraph_header_footer_fixture_for_win32 -- --exact --test-threads=1
$env:JUEONY_G099_TWO_PARAGRAPH_FIXTURES = $fixtureDirectory
cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_footnote_test::g099_direct_two_paragraph_header_footer_view_restarts_in_both_formats -- --exact --ignored --nocapture --test-threads=1
```

부모 표적이 `window::window_footnote_test::g099_two_paragraph_header_footer_restart_probe`를 별도 프로세스로 호출한다. 양형식에서 읽기 전용 EDIT의 방향, 같은 텍스트의 반대 역할, 확인과 취소, 동일 바이트 다른 물리 파일의 거절, 시각 투영·원본·현재 본문 위치·리비전·dirty·Undo를 대조한다. 기존 직속 단일 문단과 상속판 exact도 별도 회귀로 실행한다. 물리 쪽·업무·탭 불일치는 코드 가드로 보존하며 새 exact에서 해당 전환을 유발하지 않는다.

로컬에서 diff 및 소스 검토만 수행했다. 새 래퍼 타입·fixture 내보내기, Win32 격리 도달 및 재시작 결과는 중앙 검수 대기다. 각주, 편집, 상속 두 문단은 이번 범위 밖이다.

## 123차 Windows 실행 결과

정규 259의 격리 래퍼에서 시료 내보내기 exact가 1건 종료 0이었다. 생성 HWP SHA-256 `edda040aa2357ead3e8551d200ac8e62d1e88a2d74c19f6c7b7bacf06759d89f`, HWPX SHA-256 `b6cd2c68923aa52459cb63372232ca4dd3ca7e958f4af8b4b8efe8c9b206bbf7`. 두 시료의 지문은 실행 전후 동일했다.

승인된 격리 Windows에서 새 양형식 두 문단 재시작, 기존 직속 머리말 저장 후 복원, 기존 상속 쪽 복원 세 exact가 모두 통과했다. 각 실행은 부모와 재시작 자식 1건씩, 모두 종료 0이었다. 직접 두 문단이 든 합성 HWP·HWPX에서 역할별 방향 있는 선택, 다른 역할에서의 독립 선택, 읽기 전용 내용, 기존 본문 위치·리비전·Undo 및 원본 보존을 확인했다. 완전히 같은 바이트로 파일을 교체한 뒤 이전 선택은 적용되지 않았다.

로컬 적용 전 코드와 시험의 patch ID `69071460e8db82e9de50ff7bf367b0e8db2184e1`는 후보와 일치한다. 봉인 Win32 EXE SHA-256 `35c4a92bf1d0c6d875985e93f83f8a3e947dd4b67b4a415cf0b2f3ce29757cf3`, `build/nr26/preserved-batch123-g099/hwnd/actual/results.json` SHA-256 `6f2aaf01602d3554435166f38cda045e2687c6268f7b9c677614818476676248`. 각주와 상속 두 문단 보기, 실제 여러 업무 전환 대조는 후속 범위다.
