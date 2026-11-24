# NR-19 G127 모아찍기 선택 순서와 미리보기 범위

제품 소스 기준 `87c71f8a34c4b402af26a86a91329b535f77951f`. 정규 Win32 메뉴의 인쇄 미리보기는 `window.rs`의 `WindowState::preview_print`에서 전체 범위 `0..count`로 PDF를 만든다. 미리보기는 연속 범위와 그 범위의 PDF를 받아 공급 순서대로 시트를 채운다. PDF 사본 저장도 같은 스냅샷을 사용한다. 1·3·5쪽 같은 비연속 선택이나 홀짝 필터를 미리보기 또는 2/4쪽 PDF 사본에 전달하는 메뉴 기능은 없다. `print_workflow.rs`의 홀짝 및 역순 선택은 별도의 인쇄 경로에서 적용된다.

| 관찰 대상 | 검증 결과 |
| --- | --- |
| 실제 Win32 미리보기 HWND | 별도 소유자 창에서 연속 3–4쪽 PDF를 넣는 기존 시험이 통과했다. 합성 HWP/HWPX와 A4/Letter 가로·세로의 8조합에서 1/2/4쪽 모드를 실제로 그렸다. |
| 선택 순서와 빈 칸 | WinRT→GDI 메모리 시험에서 HWP/HWPX, A4/Letter 가로·세로, 역순 홀수 5·3·1 및 역순 짝수 4·2를 2/4쪽 모드로 검증했다. 5·3·1은 각각 2시트와 1시트였고 두 모드 모두 마지막 칸 하나가 비었다. 4·2는 두 모드 모두 1시트였고 빈 칸은 각각 0개와 2개였다. 각 시트의 순서, 여백과 빈 칸의 흰색, 양형식 입력 파일 바이트 보존 단언이 통과했다. |
| 비연속 1·3·5쪽 PDF | 정규 메뉴에 기능이 없어 화면이나 저장 파일을 검증할 수 없다. |
| 한 번의 렌더 범위 | 고정 소스의 `print_preview.rs::render_sheet`는 한 작업에서 현재 시트의 마지막 쪽까지 각각 한 번 래스터한다. `print_preview_pdf.rs::impose`는 한 번의 192 DPI 사본 저장에 공급된 PDF의 각 쪽을 차례로 한 번 래스터한다. 별도의 시트 요청이나 모드별 저장은 새 렌더를 시작할 수 있다. 이번 HWND 시험에서 호출 수를 계측하지 않았다. |

기존 `a044-wire-build.log`의 `jueony_editor_native-affd3718232b2c44.exe` 테스트 캐시를 재사용했다. 실행 파일 SHA-256은 `2012e8151198540779a19e4b3759a783c398ec937b3380ea2246269a9acbb507`이다. 이 실행의 동적 결과는 캐시 바이너리 범위이며, 메뉴와 렌더 경계는 위의 고정 제품 소스에서 확인했다. 신규 링크, 물리 출력 및 성능 계측은 수행하지 않았다. 로그에는 D2Coding 대체 글꼴 부재 경고가 있어 이번 시험은 글꼴 품질의 근거로 쓰지 않는다.

재현은 기존 테스트 바이너리에 아래 필터를 하나씩 전달한다. 격리 합성 프로필을 사용하고 `JUEONY_G127_OUTPUT`과 `JUEONY_G127_PREVIEW_DIR`을 같은 전용 출력 폴더로 지정한다. HWND 시험은 기존 비활성 데스크톱 실행 방식으로 실행한다. 세 실행 모두 종료 코드 0이었다.

| 필터와 인수 | `build/rhwp-wrap/g127-order` 내 로그 SHA-256 |
| --- | --- |
| `print_sink::tests::native_g127_sources_and_memory_sheets --exact --ignored --test-threads=1 --nocapture` | `3960980fcd2e3027e2f1f2c692cdf39e3de235ef962cf4e9d3a2d591ce21657b` |
| `print_preview::tests::owned_preview_navigates_a_real_two_page_pdf --exact --ignored --test-threads=1 --nocapture` | `70dd503cb85a11c6b1ddd20199ae07b2f22b28b3033711552f0b50c38238a4a6` |
| `print_sink::tests::winrt_color_pages_stream_in_selected_order_through_memory_dc_without_spooling --exact --test-threads=1 --nocapture` | `1978957c20733b3c41184fb31ff1715f76ff7379eeaf94ebfc61439b09929209` |
