# NR-18 G111 문단 스타일 창과 새 탭의 보기 범위

기준은 `127f87daf87d02c8475fd7f3779ab98a36c1045f`다. [기존 G111 근거](nr-18-g111-native-view-restart.md)의 프로필 시작 보기와 문서별 보기 분리를 사용한다. 문단 스타일 생성은 현재 탭·업무·문서·선택을 확인하는 서식 경로와 창이 열린 동안 파일 명령을 차단하는 기존 가드를 사용한다.

기존 Win32 스타일 창 테스트에 HWP·HWPX 시나리오를 추가했다. 합성 프로필의 시작 보기는 실제 크기, 열린 문서의 보기는 폭 맞춤으로 설정한다. 스타일 이름 입력창이 열린 동안 주 창에 실제 새 탭 메뉴 명령을 보내고, 모달 입력 초점과 기존 탭이 유지되는지 확인한다. Escape로 닫고 같은 명령을 다시 실행하면 새 탭은 실제 크기와 편집기 초점을 얻고 파일에 바인딩되지 않아야 한다. 새 탭을 닫으면 원래 문서의 경로·리비전·폭 맞춤이 유지되고 전역 보기 설정 파일 및 원본 문서 바이트가 바뀌지 않아야 한다.

고정 256패치 엔진 `2d33cc40da36477e`의 Windows GNU 오프라인 캐시와 현재 래퍼·편집기 소스로 메타데이터만 검사했다. 메타데이터 검사 명령과 로그는 작업트리의 `build/rhwp-wrap/g111-style-owner-127f87daf`에 있다. `baseline-win32.log`는 이전 G091에서 이미 링크된 바이너리로 같은 테스트의 기존 항목을 실행한 로그다. 두 형식에서 기존 모달 초점, 취소, 오래된 탭·업무 거절이 통과했다.

새 항목은 링크 이후 아래 표적으로 실행할 수 있다. 이번 차수의 병행 링크 제한으로 새 실행 파일, 새 항목의 실제 HWND 동작 및 설치본은 미검증이다. 제품 코드는 변경하지 않았다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native n020_style_modal_routes_keys_to_the_owned_dialog_and_rechecks_context -- --nocapture --test-threads=1
```
