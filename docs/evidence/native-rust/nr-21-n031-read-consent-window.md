# NR-21 N030–N032 Win32 문서 읽기 승인

고정 기준은 `c7b792f923b47560d9b0c8b58e158552729f210a`이다. 시험 빌드에만 포함되는 어댑터가 활성 문서의 본문 선택에서 구역·문단, Unicode 스칼라 오프셋, 선택한 원문과 최대 조회 횟수를 계산한다. 소유 Win32 확인 창은 읽기 전용임을 표시하고 취소를 기본 버튼으로 설정한다. 확인 뒤 현재 선택과 문서 리비전을 재확인한 경우에만 기존 합성 읽기 Wire를 연다. 완료 결과는 별도의 소유 Win32 읽기 전용 창에서 확인한다.

시험 드라이버는 실제 모달 창의 제목과 컨트롤 텍스트를 읽고 소유 창을 대조한 뒤 취소 또는 확인 버튼 명령을 보낸다. 기존 로컬 JSON 경로만 구동하며 읽기 이외의 도구를 노출하지 않는다. 같은 시험에서 원본 파일, 리비전, 미저장 상태 및 Undo를 확인한다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW, 기존 고정 준비 엔진과 격리 오프라인 Cargo 캐시를 사용한다. 실행 프로세스의 TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE은 합성 디렉터리로 지정한다. `$testExe`는 첫 명령의 앱 시험 바이너리 경로다. 격리 Win32 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
& $testExe --exact window::window_tabs_test::native_local_read_loop_uses_the_approved_active_document --ignored --test-threads=1 --nocapture
```

제품 메뉴·외부 제공자 연결, 실제 사용자 문서와 계정은 범위 밖이다. 변경은 기존 시험 어댑터와 시험 호출부에 한정했다.

## 실행 결과

오프라인 앱 시험 바이너리 빌드와 Win32 표적 실행은 모두 종료 코드 0을 반환했다. 1건 통과·0건 실패·419건 필터 제외였으며, HWP와 HWPX에서 각각 실제 취소·확인·결과 확인 버튼 명령을 기록했다. 초기 단일 버튼 결과 창은 격리 드라이버가 닫지 못했다. 최종 시험은 승인 창과 같은 표준 버튼 구성을 사용했다. 실행 로그는 build/g124/n031-consent-window.log이며 SHA-256은 584fd200b4e0d75034695cc1fe2a6a3ac9d2b3c2f919407455dc7264a5c39460 이다. 빌드 로그는 build/g124/n031-consent-build.log에 있다.
