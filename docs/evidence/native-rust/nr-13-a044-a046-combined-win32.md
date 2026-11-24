# NR-13 A044–A046 단색 배경 및 바탕쪽 결합 회귀

기준 dd2b6e79be4f8e855d78541e0b787e6bb6ecafbe에서 기존 격리 Win32 표적에 합성 문서 한 쌍을 추가했다. 제품 코드는 변경하지 않았다. 255패치 준비 엔진 14adbbf83c779371과 같은 Windows GNU Rust 1.93.1 기능 플래그 및 오프라인 Cargo 캐시를 재사용한다.

동일 문서에서 기존 확인 창을 통해 단색 배경, 직접 소유한 한 줄 바탕쪽 지정, 삭제를 순서대로 적용한다. 각 단계에서 다음 단계 이전에 캡처한 다른 종류의 승인을 적용해 거절과 리비전·페이지 불변을 확인한다. 배경 적용 전후 페이지에서 배경 필드만 달라야 한다. 텍스트 지정 전후에는 바탕쪽 텍스트 런만 추가돼야 한다. 삭제 뒤는 배경만 설정한 페이지와 같아야 한다. 같은 형식의 새 사본을 열어 같은 페이지를 대조한다. Undo 세 번으로 지정, 배경, 원래 페이지를 역순 복원하고 원본 바이트를 확인한다.

## 재현

TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE을 합성 위치로 설정한다. Windows 데스크톱 생성 권한이 필요하다. $testExe에는 Cargo가 출력한 앱 시험 바이너리의 절대 경로를 넣는다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
$env:JUEONY_NR23_WIN32_MACRO_TEST_CHILD = '1'
& $testExe --exact preview::tests::nr23_win32_cell_modal_cancel_approve_and_single_undo --test-threads=1 --nocapture
```

외부 제공자와 한글 2024, 실제 사용자 문서·프로필은 이 검수 범위 밖이다.

Windows 오프라인 표적 빌드 및 격리 실행 종료 0. 1건 통과·0건 실패·457건 필터 제외였다. HWP/HWPX 모두 세 승인·오래된 승인 거절·페이지 및 원본 보존·재열기·세 Undo를 확인했다. 실행 로그 build/g124/a044-a046-window.log SHA-256 3ED09EC6FD48D3CEC57D5D8C18B012565AD49D2A3C839F60BADE21838D160230. 빌드 로그 build/g124/a044-a046-target-build.log.
