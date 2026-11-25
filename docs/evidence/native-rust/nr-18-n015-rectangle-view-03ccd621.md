# NR-18/N015 단일 본문 사각형 보기 저장 포트

기준 `03ccd621be97bf889aa6aad6d71ce1813e1640e7`. 기존 Win32 검수는 한 개 직접 본문 사각형을 선택할 수 있으나 탭 전환과 재실행 뒤 포커스가 복원되지 않는 것을 확인했다. [기존 Win32 검수](nr-25-n015-837c95c2-rectangle.md)

독립 뷰 포트는 깨끗하게 저장된 문서의 업무·정규 문서 경로 범위와 내용 지문을 받은 뒤, 편집기의 `rectangle_selection`에서 정확한 사각형 타입·쪽·본문 주소·크기를 읽는다. 단일 보조 `.rectangle.json` 파일은 기존 스키마 1 선택 저장, 쓰기 잠금, 스냅샷 대조 및 원자 게시를 사용한다. 복원은 현재 내용 지문을 먼저 확인하고 새 리비전에서 같은 주소가 같은 쪽의 같은 사각형 크기로 해석될 때만 유효한 `RectangleSelection`을 돌려준다. 호출자는 기존 보기 바인딩과 같이 깨끗한 활성 문서의 실제 내용 지문을 공급해야 한다. 창에서의 포커스 적용, 복수 선택 및 혼합 개체 순서는 연결하지 않았다.

격리 Windows GNU Rust 표적 1건이 통과했다. 기존 serde/tempfile 캐시로 `build/rhwp-wrap/n015-rectangle-03ccd621/probe.ps1`을 실행했다. 실제 새 포트와 기존 저장·조회·잠금 코드를 연결하고 편집기 사각형 조회와 폐기 디렉터리 초기화는 합성 대역으로 제공했다. 파일 재조회, 다른 업무, 변경한 내용 지문, 오래된 리비전, 틀린 컨트롤, 오래된 저장 스냅샷의 거절과 합성 문서 원본 보존을 확인했다. 권한 또는 ACL 변경은 없었다.

두 형식의 실제 편집기 테스트는 기존 사각형 시료를 HWP/HWPX로 저장해 다시 열며, 아래 단일 명령으로 재현한다. 엔진이나 앱은 새로 빌드하지 않아 이 테스트와 실제 HWND 복원은 미실행이다.

~~~powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib rectangle_view_preserves_exact_owner_and_rejects_stale_file_or_workspace
~~~

격리 실행 로그 probe.log의 SHA-256은 c4b584bd279c698595a09c548191e3b04157eb6149daa69563b184c0013aa9e2.

## Win32 연결 후속

기준 `996a0f811cc3eea3148061bb79c5777f38bf70a8`. 기존 보기 저장·열기 이벤트에서 단일 본문 사각형을 보조 파일에 저장·복원한다. 선택의 업무 소유를 재검사하고 현재 탭·파일·쪽·사각형 주소와 치수가 맞는 경우만 포커스를 복원한다. 기존 본문·셀·PNG의 저장 선택이 있으면 그 선택이 우선한다. 사각형 게시에 실패하면 기본 선택이나 보기를 덮지 않는다. 보조 파일과 기본 보기 파일은 각각 원자적으로 게시되며 하나의 다중 파일 트랜잭션은 아니다.

캐시된 256패치 엔진 `2d33cc40da36477e`의 아카이브 SHA-256은 `4e551c6ae8ba8805064a74eab8f8f3729eb3e00d999d15b7e5d794857b2cf406`이다. Rust 1.93.1 Windows GNU의 직접 표적 링크만 실행했다. 최종 앱 표적의 링크 진입 가용 메모리는 4,937,334,784바이트였다. 전체 빌드와 제품 설치는 수행하지 않았다.

무시 경로 `build/rhwp-wrap/n015-rectangle-hwnd-996a0f81`의 `window.ps1`은 `window::window_tabs_test::root_rectangle_boundary_keeps_only_live_single_selection` 하나를 `--exact --nocapture --test-threads=1`로 실행한다. 최종 로그 `window-final.log`는 1건 통과다. 실제 두 형식의 HWND 클릭과 Ctrl+클릭, 포커스, 탭 전환 및 정상 종료 뒤 새 프로세스에서의 같은 업무 복원, 다른 업무 거절과 원래 업무 복귀, 같은 경로에 놓은 다른 문서 거절 및 합성 원본 보존을 확인했다. `page-probe.ps1`의 실제 엔진 표적 1건도 통과했다. 양형식 저장 시료에서 잘못된 페이지를 가진 직렬화 지문을 거절했다. 잘못된 페이지 표적은 독립 저장 포트에서 실행했다.

HWND 실행 파일 SHA-256 `3b3f93b33d343d69d0987bd3a04b4145cc089750ec69cec4cfeb57b270ea87b3`, 로그 SHA-256 `a5f340884b5599a1c2f8fb38ed8b41313955bde835810e883938dca61c1e75db`. 혼합·다중 선택, 설치 본체의 Known Folder 및 두 파일 중 하나만 쓰기에 실패하는 실제 권한 환경은 미검증이다.
