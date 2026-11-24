# NR-21 N031/N032 Win32 문서 조회 경계

기준은 `9efc550d98d41ecabf23e64c9c6795ff9807674a`이다. 비활성 Win32 데스크톱에서 실제 편집기 창과 문서 탭을 만들고 합성 HWP·HWPX를 연다. 기능 플래그가 있는 시험 빌드에서만 활성 미리보기가 현재 편집기와 리비전을 사용해 읽기 실행기를 만들고 구동한다. 명시적 합성 승인 콜백은 거절과 현재 리비전 승인을 모두 검사한다. 출력은 창의 기존 알림 경로에 목록 수와 확인한 합성 문자열을 전달한다.

각 문서에서 주소 목록 최대 40개와 다음 오프셋, 정확한 이모지 포함 스칼라 범위, 일시 오류 후 재계획, 재시도 1회 초과, 누적 4,000 스칼라 초과, 도구 8회 초과를 검사한다. 새 탭은 이전 탭의 관찰을 받지 않는다. 원래 탭으로 돌아와 리비전, 미저장 여부, Undo 및 원본 바이트를 대조한다. N030의 누적 고유 문단 40개 제한은 기존 포트에 남아 있다. 8회 호출 제한이 있는 이 창 검사는 목록 40개 경계를 직접 검사한다.

## 재현

기존 준비 엔진, Windows GNU Rust 1.93.1, LLVM-MinGW 및 격리 오프라인 Cargo 캐시를 재사용한다. TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE은 합성 디렉터리로 지정한다. `$testExe`는 첫 명령에서 출력한 바이너리 경로다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
& $testExe --exact window::window_tabs_test::native_local_read_loop_uses_the_approved_active_document --ignored --test-threads=1 --nocapture
```

데스크톱 생성 권한이 필요하다. 실제 승인 대화상자 및 제품 메뉴·공급자 연결은 미검증이다. 외부 통신, 실제 키·사용자 문서, 시스템 파일을 조회하는 도구 및 문서 쓰기 도구는 연결하지 않았다.

## 실행 결과

Windows 오프라인 앱 시험 바이너리 빌드 종료 코드는 0이었다. 표적은 HWP와 HWPX를 모두 실행했고 1건 통과·0건 실패·412건 필터 제외였다. 실행 로그는 build/g124/n031-n032-window.log에 있으며 SHA-256은 771675693187080a7d0e128172bd55d2b8957e644c83b1892a5956e4f85108d5 이다. 빌드 로그는 build/g124/n031-n032-window-build.log에 있다.
