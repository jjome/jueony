# NR-16 G018 중첩 캡션 요청의 Windows 결과 판정

기준 `5aa1b6dca7ab256c6d32fe3f791f876965468cc2`. 기존 G018의 표 채우기·쪽 범위·보기 백업·Agent 거절 기준을 실제 중첩 표 캡션 수동 메뉴 1826/1834에 적용했다. 두 메뉴는 공통 캡션 처리기를 사용한다. 1838은 읽기 전용 글상자 보기로, 별도 보기 레코드를 쓰며 문서 편집 성공 메시지를 표시하는 호출이 없다. 비교는 소스로 수행했다.

기준의 캡션 처리기는 취소와 잘못된 새 값을 알림 없이 반환해 직전 성공 문구를 남길 수 있었다. 적용 직전의 원본 지문 확인은 있었지만 현재 업무 소유 파일의 보호 정책은 확인하지 않았다. 기존 파일 보호 판정과 상태줄 알림을 재사용해 진입 및 적용에서 보호 상태를 검사하고, 취소·같은 값·형태가 잘못된 값에 성공과 구별되는 메시지를 표시한다. 기존 지원 범위와 성공 메시지, 정상 제품 명령은 유지한다.

```powershell
cargo test --offline -j 1 --release --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- window::window_selection_read::tests::native_n006_edits_positioned_caption_after_approval --exact --nocapture --test-threads=1
```

격리 표적은 HWP·HWPX의 위·아래 캡션에서 선택 없음, 검토 취소, UTF-16 모양이 다른 값, 검토 중 물리 파일 교체, 검토 중 또는 사전 보호에 대해 결과 알림과 리비전·Undo·원본을 대조한다. 유효한 캡션만 실제로 바뀌는지 같은 형식 재열기 및 Undo/Redo로 대조한다. Agent 런타임 대조와 메뉴 1838 HWND 회귀는 이 후보 범위 밖이다.

Windows GNU Rust 1.93.1과 준비 엔진 `2d33cc40da36477e`의 오프라인 의존성을 재사용했다. 최종 단일 링크 시작 시 가용 메모리는 3,892,604 KiB였다. 위 표적 1건이 통과했고 종료 코드는 0이다. 표적에 포함된 왼쪽·오른쪽 캡션도 양형식 취소, 물리 원본 교체 및 정상 승인/Undo/Redo를 통과했다. 로그는 작업트리의 `build/g018-nested-verdict/Verdict-run.log`와 `Verdict-exit.log`에 있다.
