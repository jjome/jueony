# NR-02 R04 쪽 번호 위치의 공개 문서 계약

후속 후보 `196f37a9d87784c946e89f70055e0fe199f82beb`. 기존 스타일 후보와 그 근거 위에 별도 커밋으로 적용했다. 공개 조회·변경과 내부 문서 포트는 네이티브 `PageNumberPlacement` 및 `PageNumberLocation`을 사용한다. 소유 문단의 구역·문단 인덱스, 위/아래 가운데의 값과 동등성, 이전 위치 확인 및 기존 오류 매핑을 유지했다. 변환은 기존 rhwp-wrap 어댑터에만 두었다. Win32 메뉴 1822와 TSF, 오래된 탭·업무·파일·보호 검사 순서는 수정하지 않았다. 기존 양형식 메뉴 시험의 저장본은 이제 공개 façade로 재열어 소유 위치, 본문, 배치 및 Undo/Redo를 확인한다.

Windows GNU 1.93.1에서 같은 257 의존 산출물을 읽기 전용으로 재사용했다. `--emit=metadata`의 일반 라이브러리, 외부 통합 시험, 격리 기능 라이브러리 및 격리 앱 시험은 각각 종료 0이다. 명령과 원시 로그는 `build/rhwp-wrap/validation-196f37a9d-page-number`에 있다. `git show --check` 통과. #16 링크 기간에 새 실행 파일은 만들거나 실행하지 않았다.

다음 실행은 외부 `n021_public_page_number_placement_round_trips_both_formats`와 Win32 `n021_menu_revalidates_and_saves_hwp_and_hwpx`다. 외부 시험은 HWP 추가와 기존 번호가 있는 HWPX의 위치 변경, 오래된 개정 거절, 같은 형식 인코딩·재열기·쪽 배치, Undo를 검사한다.
