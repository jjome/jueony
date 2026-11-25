# NR-11 A008/A009 Windows 제품 메뉴 재검증

기준 `676a01487204ae154971aabd6176c916b521b67e`. 예전 `cb2179f2` 디버그 하니스 소스와 비교해 `apps/editor-native/src`, 앱 manifest·lock, 엔진의 차이가 없음을 확인했다. `apps`와 `engine` 전체 비교에서 달라진 것은 별개 `native_section_merge.rs` 통합 테스트뿐이었다. 기존 `window.exe`의 기록된 SHA-256과 테스트 목록을 확인했으나 복사 전에 다른 작업트리의 바이너리가 사라졌다. 이 기준의 앱 테스트 하니스만 기존 오프라인 의존성으로 직접 빌드했다. Windows GNU Rust 1.93.1, 준비 엔진 `2d33cc40da36477e` 256패치.

실행 진입점 `build/a008-a009/prepare.ps1`, `link.ps1`, `isolated-run.ps1`. 각 표적은 별도 폐기 TEMP/TMP, APPDATA, LOCALAPPDATA에 합성 파일과 정책을 사용하며 실제 승인 동작은 로컬 WinHTTP 모의 응답으로 진행한다. 테스트 이름은 `native_openai_a008_next_style_release_menu`, `native_openai_a009_release_menu`이고 두 실행 모두 `--ignored --exact --nocapture --test-threads=1`로 제한한다.

최종 두 표적 각각 1건 통과, 종료 0. A008(메뉴 1648)은 각 형식에서 승인 한 번, 다음 스타일 링크 재열기, Undo 후 기존 링크 재열기, Redo와 문단 끝 Enter 뒤 새 문단의 올바른 스타일 및 원본 문구를 대조했다. A009(메뉴 1641)은 각 형식에서 바뀐 이름과 Undo 후 기존 이름을 사본에서 읽고, 스타일 ID와 문구가 보존됐음을 확인했다. 두 표적 모두 별도 전송 거절, 편집 취소, 다른 탭 거절, 승인 메시지 재전달 및 원본 파일 바이트 보존을 확인했다.

비활성 데스크톱의 첫 실행에서는 A008 선택창 위치가 고정되지 않아 전송 확인창까지 도달하지 못했다. 기존 테스트 위치 지정 기능을 A008 하니스에 연결한 뒤 두 표적을 다시 실행해 통과했다. 변경은 테스트 구성에 한정된다. 원시 로그는 `build/a008-a009/A008/run.log`, `build/a008-a009/A009/run.log` 및 첫 실패 `build/a008-a009/A008/initial.log`다. 실제 모델 또는 설치 키트, 한글 직접 비교는 범위 밖이다.
