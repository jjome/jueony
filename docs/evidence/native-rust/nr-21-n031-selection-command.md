# N031 선택 범위 읽기 확인

기준은 75bf17b0이다. 편집 메뉴에서 **선택 범위 읽기 확인**을 선택하면 한 본문 문단의 현재 선택을 표시한다. 승인 창은 취소가 기본이며, 확인하면 문서와 선택을 다시 대조하고 승인한 텍스트만 별도 결과 창으로 표시한다. 다시 명령을 실행하면 새 확인을 요청한다. 기존 복사 경로와 단축키는 그대로 사용한다. 외부 전송·자동 모델 호출·저장 명령은 이 경로에서 사용하지 않는다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW, 기존 고정 준비 엔진과 격리 오프라인 Cargo 캐시를 쓴다. TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE은 합성 디렉터리로 지정한다. 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
& $testExe --exact window::window_tabs_test::native_local_read_loop_uses_the_approved_active_document --ignored --test-threads=1 --nocapture
```

검수는 합성 HWP/HWPX에서 정규 Win32 메뉴 명령을 보내고 실제 기본 취소·승인·결과·다시 실행을 검사한다. 변경된 선택과 다른 탭은 생산 승인 포트에서 거절되는지 대조하며 원본 파일, 리비전, 미저장 상태, Undo를 확인한다.

기준 전체 SHA 75bf17b0604677a9967e21e98986f4761db447a7. 오프라인 Windows 빌드와 표적은 종료 0, 1건 통과·0건 실패·433건 필터 제외. 실행 로그 build/g124/n031-command-window.log SHA-256 4AEF9BE30AB3411015B9780A21516C6CE7C013DE7CA1040F2B8483495AEB2827.
