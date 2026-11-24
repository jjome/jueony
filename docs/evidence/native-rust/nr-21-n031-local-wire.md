# NR-21 N031 로컬 JSON 읽기 연결 검수

고정 기준은 `c3a3efbd3335d2613b5775719bcba6f52cc4d00a`이다. 기존 비활성 Win32 창과 시험 전용 승인 어댑터에 단일 메모리 교환 콜백을 연결했다. 승인 콜백에는 활성 버전, 대상 문단, 정확한 Unicode 스칼라 범위를 전달한다. 거절하면 실행기를 만들지 않는다. 전송 형태는 이 시험의 합성 프로토콜이며 제공자별 제품 Wire 설정을 사용하지 않는다.

요청은 시작, 범위에 해당하는 목록 주소, 요청한 읽기 결과 중 하나만 전달한다. 파일 경로, 인접 문단, 범위 밖 본문은 요청에 담지 않는다. 합성 응답은 `list`, `read`, `complete` 중 하나이고 필요한 필드를 모두 가져야 한다. 1,024바이트를 넘는 응답, 추가·중복 필드, 알 수 없는 작업과 결과 없는 조기 완료를 거절한다. 정확한 문단 주소 및 범위를 벗어난 읽기는 로컬에서 거절한다. N031 예산과 N032의 실행당 재계획 1회는 기존 실행기가 집행한다.

기존 Win32 표적 안에서 양형식의 승인·거절, 정확한 요청 JSON, 이모지 읽기, 재계획과 한도, 취소, 새 탭으로 바꾼 뒤 옛 관찰 전달 차단을 시험한다. 이후 원래 탭의 리비전, 미저장 상태, Undo 및 원본 바이트를 대조한다. N004 편집 경로, 제품 메뉴·실제 동의 창·공급자, 외부 통신과 쓰기 도구는 범위 밖이다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW, 기존 고정 준비 엔진과 격리 오프라인 Cargo 캐시를 사용한다. 실행 시 TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE에 새 합성 위치를 지정한다. `$testExe`는 Cargo가 출력한 앱 시험 바이너리다. 비활성 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
& $testExe --exact window::window_tabs_test::native_local_read_loop_uses_the_approved_active_document --ignored --test-threads=1 --nocapture
```

## 실행 결과

고정 기준의 Windows 오프라인 앱 시험 빌드와 표적 실행은 각각 종료 코드 0을 반환했다. 합성 HWP·HWPX를 모두 실행한 표적은 1건 통과·0건 실패·415건 필터 제외였다. 실행 로그는 build/g124/n031-wire-window.log이며 SHA-256은 aba4903690cdd53ad60b4037e2f4014d4e246e421b3abfd5c54e8552dc14ee94 이다. 빌드 로그는 build/g124/n031-wire-build.log에 있다.
