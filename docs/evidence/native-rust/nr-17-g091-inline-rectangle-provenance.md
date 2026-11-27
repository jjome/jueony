# NR-17 G091 · 인라인 Rectangle 편집의 조판 경계

기준 `1bd49fd62`. 개체 선택 재시작 표적 `12a481fc1`을 `ac1cb47d3`으로 이식했다. 이 후보는 인라인 편집을 켜지 않는다.

## 현재 연결과 차단

- `objects::preview_text_box`는 직접 본문 Rectangle의 소유 주소와 바운드를 준다. 기존 `restorable_selection`은 회전·변환 없는 한 문단의 개체·모달 선택 적격 조건이다. 글자별 hit zone이나 삽입점을 제공하지 않는다.
- 고정 엔진의 `shape_layout`은 글상자 하위 텍스트 런을 만들 때 `CellContext::in_textbox`, 부모 문단, 컨트롤 경로, 내부 문단과 `TextRunNode::char_start`를 보유한다. 같은 컨텍스트를 쓰는 연결 글상자 오버플로도 있으므로 컨텍스트 일치만으로 원본 story를 승인할 수 없다. 대상 Rectangle의 유일한 렌더 서브트리, 정확한 모델 텍스트 구간 및 완전한 범위 일치가 필요하다.
- 앱이 받는 `PageTextRun`에는 텍스트·런 사각형·스타일이 있지만 그 소유자와 모델 구간이 없다. 엔진 `layout_positions`는 일부 런에만 있고, 실제 캔버스는 별도로 구성한 DirectWrite `TextSpan`을 그린다. 런 폭을 글자 수로 나누거나 엔진의 advance를 DirectWrite 경계로 대신 쓰는 방법으로는 화면과 같은 hit/caret을 입증할 수 없다.
- `WM_CHAR`·본문 TSF가 사용하는 `Preview::tsf_text_snapshot`과 일반 편집의 현재 위치는 본문·셀에 결속된다. 모달의 글상자 편집 포트는 정확한 story를 편집하지만 캔버스의 입력 대상은 제공하지 않는다.

## 다음 구현 단위

1. 한 개의 직접 Rectangle과 한 문단으로 제한해 렌더 서브트리·모델 주소·현재 개정·런 인덱스·UTF-8/UTF-16 범위를 하나로 반환한다. 겹침, 잘린 런, 다른 story, 세로·회전·변환, 연결 오버플로 및 표시 문자열 치환을 거절한다. 우선 같은 렌더 투영에 들어가는 런과 정확하게 대조한다.
2. 실제 그리기에 사용한 `IDWriteTextLayout`과 원점에서 hit와 caret을 구한다. 표시는 `HitTestTextPosition` 및 기존 `HitTestTextRange`와 같은 좌표계를 사용한다. 입력은 `HitTestPoint`의 클러스터 경계를 검증된 모델 범위로 변환한다. UTF-16 surrogate 내부나 클러스터 중간, 잘린 영역은 승인하지 않는다.
3. 그 뒤에 별도 캔버스 대상에 탭 인스턴스·개정·쪽/레이아웃·Rectangle·문단·방향 있는 선택 범위를 둔다. 현재 대상과 화면이 유지된 완결 입력만 기존 글상자 편집 포트에 넘긴다. 본문 TSF에 전달하지 않으며 진행 중인 조합이나 탭/개체 변경은 편집 없이 취소한다. 기존 모달은 유지한다.

## 예정 표적

- 래퍼 `rhwp::cell_search_geometry::g091_direct_rectangle_story_runs_match_owned_canvas_projection`은 기존 합성 HWP/HWPX의 한 Rectangle에서 모델 텍스트와 컨트롤 경로를 확인하고, page run 인덱스·바운드·UTF-16 조각을 대조한다. 잘못된 컨트롤 주소는 조각을 얻지 못해야 한다. 이 표적은 키 입력이나 글자별 좌표를 입증하지 않는다.
- 기존 HWND `window::window_tabs_test::window_table_caption_test::g091_rectangle_canvas_selection_returns_after_forced_restart`는 캔버스 개체 선택만 다룬다.
- 포트 연결 뒤 별도 HWND에서는 실제 캔버스에서 범위를 지정하고, 다른 탭·다른 도형·미완성 조합 입력을 거절하는지 확인한다. 같은 형식 저장·재열기의 글상자 내용과 인접 본문, 타깃 아닌 도형의 지문 및 한 번의 Undo를 대조한다.

소스 대조와 `git diff --check`만 실행했다. 새 래퍼 및 기존 HWND 표적의 실행, 타입 검사와 링크는 이번 범위에서 하지 않았다.

## 50차 이후 DirectWrite 격리 실험

50차 공식 래퍼에서 위 런 소유권 표적이 통과했다. 내보낸 제품 역할의 `PageTextRun`은 여전히 런 소유 주소나 모델 범위를 제공하지 않는다. 이에 따라 다음 실험은 격리 시험 기능에서만 그리기 직후 실제 `DrawTextLayout`에 전달된 `TextSpan`을 사용한다. 별도 그리기 레이아웃을 생성하지 않는다.

정확 표적 `window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_story_run_utf16_caret_roundtrip`은 동일한 기존 HWP/HWPX 합성 파일의 직접 Rectangle을 클릭한다. 한 개로 제한된 합성 Rectangle의 런과 모델에 있는 전체 문자열을 대조한 뒤, 보충 평면 문자 앞뒤의 물리 픽셀을 실제 그리기 원점 및 DPI로 되돌려 `HitTestPoint`와 `HitTestTextPosition`을 호출한다. 결과는 surrogate 내부를 건너뛰는 story UTF-16 경계 `1`·`3`과 같은 줄의 양쪽 캐럿 좌표에 대응해야 한다. 같은 문서 개정·개체 및 원본 바이트도 확인하도록 구성했다.

이 대조는 합성 파일 하나의 명확한 모양과 문자열을 사용한다. 생산 경로의 owner-to-run 결속이나 프레임 수명 검증으로 일반화하지 않는다. 제품 연결에는 기존 래퍼의 소유권·UTF-16 범위가 같은 앱 투영 런으로 이어지는 공개 계약과, HWND·탭 인스턴스·리비전·개체·레이아웃 세대를 유지한 렌더 증표가 둘 다 필요하다. 활성 입력 대상이 바뀐 경우의 거절과 기존 replacement 포트의 연결은 그 뒤에 검증한다. 이번 후보에는 제품 입력 변경, 타입 검사, 링크 및 실행이 없다.
## 51차 이후 선택 개체의 제품 표시

기준 `43c0ded87`. 51차 실제 HWP/HWPX HWND의 DirectWrite 좌표 왕복은 `f8b0fc298`에 반영됐다. 이번에는 현재 선택된 개체 주소를 실제 그리기 프레임까지 전달했다. 그때 활성 Preview의 문서 개정과 표시 쪽이 일치하고, 표시 쪽에서 복원 가능한 Rectangle 하나가 해당 주소에 해당할 때만 외곽선을 그린다. 캔버스가 포커스를 잃거나 입력 조합·파일 모달이 진행 중이면 표시하지 않는다. 이전 프레임의 좌표를 입력 증표로 보관하지 않는다.

정확 HWND 표적 `window::window_tabs_test::window_table_caption_test::g091_selected_rectangle_outline_is_scoped_to_focused_canvas_and_tab`은 두 형식에서 실제 클릭한 개체의 외곽선 그리기 영수증, 포커스 상실·개정 변경·탭 전환 후 미표시, 원본 바이트를 확인하도록 준비했다. 실제 픽셀 비교, 타입 검사, 링크 및 실행은 아직 하지 않았다.

공개 런 투영에는 여전히 원문 story와 범위의 결속이 없다. 외곽선은 도형 선택만 표시한다. DirectWrite의 글자 캐럿/선택과 키 입력은 제품에 연결하지 않았고, 기존 본문·표·TSF·글상자 모달 경로는 유지했다.

## Rectangle story의 연속 런 증표

`6ca24a342ba2b01911629bd1589144ca833a0e83`에서 이어진 후보는 `PageTextBox.story_runs`에 같은 쪽의 연속 런 범위와 전체 story UTF-16 길이를 전달한다. 회전 없는 직접 Rectangle의 한 문단에서만 render tree의 소유 주소, 문단, 문자 시작점, 완전한 문자열 및 표시 경계를 검증해 증표를 부여한다. 각 런의 모델 범위는 앞 런의 길이를 누적한 UTF-16 위치에서 시작한다. 일반 `PageTextRun`의 계약은 그대로다.

기존 두 형식 래퍼 표적 `rhwp::cell_search_geometry::g091_direct_rectangle_story_runs_match_owned_canvas_projection`은 증표를 엔진 런과 독립 대조한다. 기존 HWND 표적 `window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_story_run_utf16_caret_roundtrip`은 이 증표의 런만 조회한다. 실제 `DrawTextLayout`으로 전달된 레이아웃을 성공한 같은 프레임에서 사용해 UTF-16 경계와 캐럿을 확인하고, 오래된 프레임·개정 및 다른 탭의 요청을 거절하도록 구성했다. 다른 탭에서는 현재 증표로 다시 성공해야 한다.

프레임 세대와 caret 조회는 격리 시험에만 존재한다. 사용자 입력을 연결하려면 현재 창과 표시 세대를 명시적으로 묶는 수명과 같은 story의 모델 변경 승인을 추가로 검증해야 한다. 이 후보에서는 `git diff --check`만 실행했다. 새 래퍼 표적과 HWND 회귀의 컴파일 및 실제 실행은 통합 차수에 남아 있다.

## 캔버스 캐럿 보기

`dbc682620bee07fcf8e324e45ab8af12984204f2` 위의 후속에서 지원되는 Rectangle을 선택하고 F2를 누르면 story의 첫 문자 앞에 읽기 전용 캐럿을 표시한다. Esc로 종료한다. 포커스를 잃거나 캔버스를 다시 클릭하거나 탭이 교체되면 모드를 닫는다. 개정 또는 개체가 바뀌면 현재 그리기에서 요청이 만료된다. 화면 좌표를 보관하지 않고 탭·개정·소유자가 일치하는 그리기에서 먼저 `DrawTextLayout`으로 그린 동일 레이아웃으로 캐럿을 구한다. 잘린 캐럿은 표시하지 않는다.

활성 중 기본 키와 문자 메시지는 본문 편집기로 전달하지 않는다. 조합이나 TSF 잠금이 진행 중일 때는 진입을 거절하고 활성 중 TSF 뷰포트를 비운다. 이 동작에서 바뀌는 것은 표시 상태뿐이다. 글자 선택 이동, story 편집과 Undo, 같은 형식의 편집 후 저장은 후속 범위다.

동일 HWND 표적 `window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_story_run_utf16_caret_roundtrip`에 F2→그리기 영수증→문자 입력 무시→Esc와 다른 개체·개정·탭에서의 미표시를 추가했다. 같은 형식으로 원본을 새 탭에 열어 기존 모드가 복원되지 않는지 확인하고 원본 바이트를 비교한다. 이번 후속은 소스와 diff 검사까지이며 Windows 타입 검사·링크·실행은 통합 검수에 남긴다.

## 첫 문자 삽입 후보

`7123331e6a5c7f3b60db88c20673cb8233eea9d2`의 읽기 전용 후보 위에서, F2 모드에 영문 또는 숫자 한 자를 허용한다. 이미 그린 캐럿의 성공 영수증과 현재 탭·개정·개체를 확인하고, 일반 HWND 재그리기에서 동일 scope의 캐럿을 다시 실제로 그린 뒤에만 기존 story 편집을 호출한다. 조합·잠금 상태는 전후에 검사한다. 캐럿은 UTF-16 위치 0이고 삽입 범위는 UTF-8 `0..0`이다. 엔진 포트가 저장 가능한 구조와 주변 글자 모양을 확인하며 편집은 한 Undo 단위다. 길이와 관계없이 삽입이 성공해 개정이 바뀐 뒤에는 Esc 또는 모드 종료 전의 후속 문자 메시지를 계속 소비한다.

같은 정확 HWND 표적에 두 형식의 F2 전·후, 첫 paint 이전, 다른 개체·탭·개정, TSF 조합, 둘째 문자 거절과 사본 재열기·이웃 캡션·원본 및 한 번 Undo를 추가했다. 혼합 글자 모양·제어·회전·다문단은 기존 proof 적격 조건에서 제외된다. Windows 타입 검사 및 HWND 실행은 통합 슬롯 대기다.

53차 후속은 두 합성 원본을 활성 폐기 업무의 실제 작업 루트 아래에서 정규 열기로 연다. `MACRO_TEST_PROFILE`이 가리키는 `Workspaces` 디렉터리를 대조하고, F2 캐럿이 그려진 뒤 `WorkspaceMutations::protect_directory`로 그 루트를 쓰기 보호한다. 같은 HWND의 입력이 기존 거절 안내를 내고 개정·글상자·dirty 상태·원본을 보존하는지 확인한다. 보호 해제 후 Undo가 아무 작업도 하지 않아야 하며, 이후 기존 양성 삽입·사본 재열기·단일 Undo를 이어서 확인한다. 이 후속의 Windows 실행은 53차에 남아 있다.

## 53차 실제 런 증표 교정

53차 `33ec7629acb37578e5093483dfadf85582c51539` HWND는 F2 전에 `typed direct Rectangle run projection`에서 종료 101이었다. 원시 stderr SHA-256은 `9bdf432e54b627182a16f28b2631d9dc0f023653dd0f859c340c2d3d456a9762`다. 같은 53차에서 만든 `nested-export-wrapper.exe`로 `--exact rhwp::cell_search_geometry::g091_direct_rectangle_story_runs_match_owned_canvas_projection --nocapture --test-threads=1`을 다시 실행해 `complete direct Rectangle story` 종료 101을 재현했다.

HWP와 HWPX의 실제 렌더 트리에는 각각 완전한 소유 런 한 개가 있었다. 이전 포함 판정이 교차 사각형 너비와 높이를 다시 뺄셈으로 산출해, 안쪽 런인데도 부동소수점 값 전체가 동일하지 않았다. 원래 사각형의 유한한 좌우·상하 경계를 직접 비교한다. 소유자, 연속 모델 문자 범위, 표시 런 동일성과 UTF-16 범위는 기존 그대로 검사한다. 양형식 원시 시료와 HWND 음성 대조는 그대로 사용한다.

격리 Windows GNU Rust 1.93.1에서 53차와 호환되는 기존 `librhwp.rlib` (SHA-256 `85b3b639559ab805267bfcf6548420324f94afa5455a38ddb599e169776aa437`)와 단일 래퍼 테스트 링크를 사용했다. 원시 로그는 이 작업트리의 `build/g091-run-containment/baseline.log`, `rustc.log`, `fixed.log`에 있다. 앱 HWND는 새로 링크하지 않았으며 다음 차수에 같은 정확 표적을 재실행해야 한다.

수정 래퍼의 정확 표적은 종료 0, 1/1 통과했다. 두 형식 모두 이전 교차 비교 결과는 `false`였고 새 증표는 1개 런의 정확한 전체 모델 문자열·UTF-16을 증명했다. `baseline.log` SHA-256은 `d88444f981d028f147412b99bc0425197171059fd6bad86362d944b366cacbce`, `fixed.log` SHA-256은 `26a89e18af62152fb943577842005afa921f2bb6392ec50b1963eb4e1aab9d1b`이다.
