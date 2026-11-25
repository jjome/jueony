# A005 OpenAI 사각 셀 병합 제안

기준 d593cddefb7baad77d02861188c058af5426d529. 내부 후보 1b223206을 먼저 이식하고 모델 메뉴에 1656을 등록했다. 기존 현재 탭·문서·2×2 선택 범위 seal을 전송 전 및 응답·편집 승인 단계에 대조한다. 기존 N045 전송 승인과 별도 문서 편집 확인을 사용한다. 고정 지시와 strict slot=0 이외의 표 좌표와 원문은 로컬에 유지한다. 기존 다중 호출 및 추가 인자 거절을 사용한다.

공식 256패치 엔진 2d33cc40da36477e와 오프라인 Windows GNU Rust 1.93.1 캐시에서 build/rhwp-wrap/g098/run-a005-model.ps1 실행. a005-model.exe native_openai_a005_rectangle_merge a005_internal_rectangle_review document_menu::tests --test-threads=1 --nocapture 3건 통과(a005-model-final.log). 합성 HWP/HWPX 실제 격리 HWND 및 모의 WinHTTP에서 전송 취소, 정책 차단, 좌표·중복 호출 거절, 선택 변경, 편집 취소와 승인, 동일 형식 사본의 후속 본문·대표 주소·네 문자열·원본 바이트 및 단일 Undo를 확인했다. run-a005-model-r10.ps1의 최신 R10 대역 50건 통과(a005-model-r10.log). 새 링크 전 여유 2GiB를 확인했다. 1653–1655 통합은 이 기준에 적용하지 않았다. 실제 계정·한컴 및 별도 일반 릴리스 링크는 미실행이다.
