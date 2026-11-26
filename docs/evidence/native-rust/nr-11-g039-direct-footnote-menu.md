# NR-11 G039 직속 각주 메뉴 1852

기준 `96b9a1b55`. 래퍼 `9d9b5d81`를 `b0335e3cc`로 이식했다. 기존 메뉴에서 본문·머리말 경로의 지원 범위를 확인한 뒤, 현재 조판 페이지의 정확한 본문 문단·제어로 소유가 증명된 유일한 직속 각주의 스타일만 선택할 수 있다. 승인 비교에 쪽·본문 문단·각주와 스타일 이름/ID를 표시하며 본문 텍스트나 마커 값을 표시하지 않는다.

승인 뒤에 기존 편집기·탭·업무·리비전·원본 지문을 확인한다. 이어 현재 렌더 페이지의 각주 주소, UTF-8 마커, 스타일 ID·모양 ID·현재 정렬을 다시 읽어 캡처와 대조한다. 기존 쓰기 정책과 단일 이력을 통해 적용하고, 정의를 상속하는 각주 한 곳의 모델·조판·동형식 재열기가 보존될 때만 변경한다.

공식 257 읽기 전용 캐시를 사용한 `build/g039-footnote-direct/run.ps1`의 래퍼 표적 12건과 시료 내보내기 1건이 통과했다. 새 시료 폴더 `build/g039-footnote-direct/menu-fixtures`의 `footnote.hwp` SHA-256은 `424b763f0e8a50e595c13ea6bcaceb3e58684c59d89cc781b1a617a5bb0a2949`, `footnote.hwpx`는 `4e9c30824e6018b97ec9a63e8f35411de04b1aa639a137b171420b913770d37d`다. 명령과 로그는 같은 build 폴더에 있다.

통합에서 위 파일과 기존 `source.hwp/.hwpx`, `header.hwp/.hwpx`를 한 합성 폴더에 모아 `JUEONY_G039_SYNTHETIC_FIXTURES`로 지정한다. 아래의 `hwp`, `hwpx`를 각 별도 프로세스에서 `--exact --ignored --nocapture --test-threads=1`로 실행한다.

- 신규 `window::window_body_style::g039_win32::g039_native_footnote_style_alignment_hwp`, `window::window_body_style::g039_win32::g039_native_footnote_style_alignment_hwpx`
- 머리말 `window::window_body_style::g039_win32::g039_native_header_style_alignment_hwp`, `window::window_body_style::g039_win32::g039_native_header_style_alignment_hwpx`
- 본문 `window::window_body_style::g039_win32::g039_native_style_alignment_hwp`, `window::window_body_style::g039_win32::g039_native_style_alignment_hwpx`

신규 HWND 표적은 승인 비교, 취소, 다른 탭과 늦은 독립 각주 변경, 단일 Undo/Redo, 실제 SaveAs 재열기, 번호·직접 글자·본문·마커와 원본 바이트 보존을 검사한다. 새 앱 링크와 HWND 실행은 통합 단계에 남아 있다.
`app-type.ps1`의 메타데이터 전용 래퍼·앱 라이브러리·격리 앱 시험은 모두 종료 0이다.
