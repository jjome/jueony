# NR-18 N015 인라인 PNG 두 개의 순서 저장 포트

기준 `6164cccadc154a5a21159a08bb7cbb08a3be6e4c`. 해당 브랜치의 문서 보기 레코드는 단일 PNG 스키마 4 및 사각형 스키마 6·7·8을 사용한다. 사각형 순서 복원과 단일 PNG의 주소·자산 지문을 대조했다. 저장 포트의 사각형 형식은 현재 단일·쌍·세 개로 구분돼 있다. 2–32개 선택 일반화를 이 저장 포트만으로 보장하지 않는다.

새 문서 보기 스키마 9는 같은 쪽의 본문 직속 인라인 PNG 두 개만 저장한다. 호출자가 현재 쪽에서 확인한 두 소유 주소를 넘기고, 복원은 정확한 두 주소·쪽·업무/파일 경로와 문서 지문, 각 PNG 자산 지문 및 크기를 모두 대조한다. 저장 순서의 마지막 주소가 활성이다. 이전 스키마 4의 JSON 구조를 유지하고 공용 비교·잠금·원자 게시를 사용한다. 같은 보기 프로필에서 다른 파일을 연 탭은 경로 지문으로 구분된다. 같은 경로·동일 바이트의 물리 파일 교체와 같은 경로의 중복 탭 인스턴스는 기존 보기 스코프와 별도다.

새 합성 시험은 같은 PNG를 쓰는 두 그림을 역순으로 저장한다. HWP·HWPX 재열기, 잘못된 쪽·주소·업무·다른 경로, 동일 픽셀과 크기지만 PNG 메타데이터가 달라진 자산, 스냅샷 충돌 및 잠긴 대상의 스키마 4 바이트 보존을 단언한다. 정적 최대값 모의 JSON은 1,300 / 2,048바이트였다. 제품 앱에서 그림 두 개의 선택·강조와 재실행을 연결하는 작업은 별도다.

40차 보관 EXE의 SHA-256 `efe53bca8312830dfc4caca4e4359a8585e59ec5512330e8010ad602ef5999f1`을 대조해 기존 `picture_boundary_restarts_only_the_last_explicit_owner`와 `n015_rectangle_triple_reopens_exact_order_in_both_formats`를 각 1건 실행했다. 두 표적이 통과했다. 원시 실행 로그는 `build/rhwp-wrap/n015-picture-pair-6164ccca/controls.log`다. 새 Rust 타입 검사·링크는 수행하지 않았다. 새 저장 포트의 정확 실행 표적은 아래와 같다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib -- --exact view_preferences::tests::ordered_inline_picture_pair_reopens_only_exact_document_and_owners
```

## 정상 Win32 진입과 재실행 후보

저장 포트 `07515aa1866aeffc9f55089d5796a3bb7a9bb6f8`을 먼저 적용한다. 후속은 현재 표시 쪽의 두 비중첩 직계 인라인 PNG만 활성 그림에서 Ctrl+Shift+클릭으로 묶는다. Ctrl+클릭은 기존 단일 그림 선택을 유지한다. 최근에 고른 주소가 활성이고 두 번째 테두리를 두껍게 표시한다. 일반 클릭은 단일 선택을 유지하고 Escape는 그림 쌍을 해제한다. 단일 그림 크기·캡션과 사각형 선택에는 그림 쌍을 넘기지 않는다. 사각형의 포인터 선택과 기존 문서 보기 저장·재실행 흐름을 공유한다. 다른 탭에는 선택을 넘기지 않으며 돌아오는 탭은 업무와 파일 바인딩을 다시 확인한다.

다음 통합 순번의 격리 앱 시험은 클릭 순서와 활성 테두리의 모델, 단일 크기·문자 입력 차단, Escape, 합성 DPI 변경, Ctrl+Tab, 정상 닫기와 새 프로세스, 다른 업무 및 같은 픽셀의 다른 PNG 자산 거절을 HWP·HWPX에서 확인한다. 양쪽 PNG는 픽셀과 크기는 같고 메타데이터만 다르다. 기존 단일 그림 및 사각형 선택의 저장·재열기도 함께 실행한다. 이번 후속 차수는 소스와 표적만 준비했다.

```powershell
& $isolatedExe --exact window::window_tabs_test::n015_inline_picture_pair_restarts_exact_click_order_in_both_formats --include-ignored --nocapture --test-threads=1
& $isolatedExe --exact window::window_tabs_test::picture_boundary_restarts_only_the_last_explicit_owner --include-ignored --nocapture --test-threads=1
& $isolatedExe --exact window::window_tabs_test::n015_rectangle_pair_ctrl_click_order_reopens_without_single_edit_focus --include-ignored --nocapture --test-threads=1
& $isolatedExe --exact window::window_tabs_test::n015_rectangle_triple_reopens_exact_order_in_both_formats --include-ignored --nocapture --test-threads=1
```

## 50차 격리 Win32 후속

- 그림 쌍 표적은 종료 코드 101이었다. 교체 시료를 다시 열 때 위치 확인 도우미에서 서로 다른 PNG 바이트를 같다고 단언했다. 후속 표적은 주소, 배치, 첫째 PNG 바이트 보존, 둘째 PNG 바이트 차이와 디코딩된 RGBA8 크기·픽셀 일치를 각각 확인한 뒤 복원 거절과 파일 보존을 확인한다.
- 단일 그림 표적도 종료 코드 101이었다. 두 번째 Ctrl+클릭이 그림 쌍으로 전환됐다. 후속 제품 코드에서 그림 쌍에 Ctrl+Shift를 요구하며 기존 단일 그림 표적을 유지했다.
- 원시 명령 인수, stdout, stderr, 종료 코드 및 SHA-256은 격리 작업트리의 무시 경로 build/rhwp-wrap/n015-picture-pair-6164ccca/batch50/에 보관했다. 그림 쌍 stderr는 D01F34E871ED315B55EB3396978BFFA4188556D01867A4BBADD8F213F466B3BF, 단일 그림 stderr는 6D36A27D116102BC48BDBDCD645693D87A670E4653A890F998E77F99200440F9다.
- git diff --check를 실행했다. 후속 두 Win32 exact는 통합 슬롯에서 실행한다.
