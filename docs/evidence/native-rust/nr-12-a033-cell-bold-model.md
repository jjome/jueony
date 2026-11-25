# NR-12 A033 셀 굵기 고정 슬롯 모델 승인

기준 `c6d84bf79a7c2713a136a1e4cd8ba44cc802ff54`. 기존 단순 셀 굵기 로컬 메뉴 1814와 같은 승인·편집을 모델 메뉴 1815에서 사용한다. 사용자가 로컬 입력창에서 명시한 굵게 또는 보통만 제안 대상으로 고정한다. 해당 값이 현재 상태와 같으면 요청하지 않는다. N045 전송에는 고정 요청과 슬롯 0만 사용하고 셀 원문·현재 및 제안 굵기·주소를 포함하지 않는다. 모델 응답 뒤 별도 편집 확인을 열며, 탭·셀·쪽·리비전·형식·파일 지문·잠금을 재확인한 뒤 적용한다.

최신 기준의 래퍼·앱 RLIB와 격리 Win32 디버그 하니스를 기존 Windows GNU 1.93.1 오프라인 캐시로 구성했다. 고정 엔진 패치 해시를 대조했다. R10 시험 대역 메타데이터 검사 종료 0. 외부 제공자와 정규 릴리스는 미실행이다.

셀 문단 정렬은 고정 rhwp 내부에 `apply_para_format_in_cell_native`가 있다. 현재 래퍼의 정렬 포트는 본문 및 머리말/꼬리말에 한정된다. 셀 내부 호출은 문단 모양 ID를 생성/재사용하고 셀 리플로우를 수행하므로, 대상 밖 문단·리소스와 조판 보존 및 HWP/HWPX 재열기를 확인하는 전용 래퍼가 선행되어야 한다. 이번 후보에는 셀 정렬 메뉴를 추가하지 않았다.

실행 파일과 직접 Rust 빌드 스크립트 및 로그는 `build/rhwp-wrap/a033-cell-bold`에 있다.

`window.exe <표적> --nocapture --test-threads=1`로 격리 Win32와 로컬 WinHTTP를 사용했다. 새 `native_openai_a033_cell_bold_release_menu`는 종료 0, 1회 통과. 양형식에서 모델 입력의 고정 문자열, 슬롯 누락·중복 및 값/좌표 주입 거절, 취소·다른 셀과 탭, 승인한 같은 셀만 바뀌는지, 이웃 치수·원문, 원본 바이트, 동형식 재열기와 한 Undo를 대조했다. 첫 시험에서 치수 편집 시료는 굵기 승인 준비 단계에서 전송창까지 도달하지 않았고, 기존 1814에서 확인한 합성 단일 글자 모양 시료로 교체해 재실행했다.

기존 `native_a033_local_cell_bold_menu_round_trip`, `native_openai_a033_cell_padding_release_menu`, `native_openai_a033_row_height_release_menu`, `native_openai_a033_width_release_menu`도 각각 종료 0, 1회 통과했다. 네 회귀와 최종 굵기 실행 사이의 변경은 굵기 시험 시료에 한정된다.
- model-native_a033_local_cell_bold_menu_round_trip.log SHA-256 81efe86266132a5b7f3cba41b540d504e3bb9063ac54b15c88b368bf5f056f27
- model-native_openai_a033_cell_bold_release_menu.log SHA-256 07ed1bc9a52f9aead3072ed4da174d2f473dd4e3db2c6fe661ece779b75128ae
- model-native_openai_a033_cell_padding_release_menu.log SHA-256 c1491b94652cf4196b687478c6fa624a643aad04084451ec39633d5cca65801e
- model-native_openai_a033_row_height_release_menu.log SHA-256 58c05789b3bed42963b4d0d93b07f9c780376652508b578ba35b9cdf57b0daec
- model-native_openai_a033_width_release_menu.log SHA-256 b576997ee51398cac47d4d04cd731db6024a718fb1eedbf4568b360f5286837a
- model-r10-check.log SHA-256 881a3d44ab3f1cba6c683b82adc79ce6c8a182d46e1a322395b87be36fc8c198
- model-relink.log SHA-256 2a4f15bb64709aeeda8ef52a97be2665a5e11373928b60c35716fb21d49b7d3f
- model-window-build.log SHA-256 04245049934b3e419f88fe5674365d8d1ba1fe403f6b3364081c1b8a4b7bdef5
- model-wrapper.log SHA-256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
