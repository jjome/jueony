# A005 OpenAI 사각 셀 병합 제안

기준 d593cddefb7baad77d02861188c058af5426d529. 내부 후보 1b223206을 먼저 이식하고 모델 메뉴에 1656을 등록했다. 기존 현재 탭·문서·2×2 선택 범위 seal을 전송 전 및 응답·편집 승인 단계에 대조한다. 기존 N045 전송 승인과 별도 문서 편집 확인을 사용한다. 고정 지시와 strict slot=0 이외의 표 좌표와 원문은 로컬에 유지한다. 기존 다중 호출 및 추가 인자 거절을 사용한다.

공식 256패치 엔진 2d33cc40da36477e와 오프라인 Windows GNU Rust 1.93.1 캐시에서 build/rhwp-wrap/g098/run-a005-model.ps1 실행. a005-model.exe native_openai_a005_rectangle_merge a005_internal_rectangle_review document_menu::tests --test-threads=1 --nocapture 3건 통과(a005-model-final.log). 합성 HWP/HWPX 실제 격리 HWND 및 모의 WinHTTP에서 전송 취소, 정책 차단, 좌표·중복 호출 거절, 선택 변경, 편집 취소와 승인, 동일 형식 사본의 후속 본문·대표 주소·네 문자열·원본 바이트 및 단일 Undo를 확인했다. run-a005-model-r10.ps1의 최신 R10 대역 50건 통과(a005-model-r10.log). 새 링크 전 여유 2GiB를 확인했다. 1653–1655 통합은 이 기준에 적용하지 않았다. 실제 계정·한컴 및 별도 일반 릴리스 링크는 미실행이다.

## fb536c95 통합 검증

기준 fb536c95, 내부 승인 이식 30eef457 및 모델 이식 e4c0bba9. window.rs의 세 충돌은 기준의 머리말·꼬리말 굵게, 읽기 재계획, 스타일 생성 및 기존 조건을 유지하고 A005 분기만 추가했다. 정적 검사에서 메뉴 ID 213개 고유, A024 1653, N032 1654, A010 1655, A005 1656, G086 1702, DOCX 1801 확인.

공식 256패치 2d33cc40da36477e 캐시로 build/rhwp-wrap/g098/run-a005-fb536c95.ps1 실행. 같은 소스와 새 래퍼·앱 라이브러리를 사용해 표적 HWND 모의 WinHTTP, 내부 승인과 메뉴 ID 3건 통과(a005-fb536c95-winhttp.log), R10 51건 통과(a005-fb536c95-r10.log), 일반 앱 진입점 rustc 오프라인 메타데이터 검사 통과(a005-fb536c95-bin.log). 일반 앱 전체 링크 및 Cargo 릴리스는 이 검사 범위 밖이다. 링크 직전 가용량은 최소 2,483,624 KiB였다. 같은 Win32 바이너리의 A024·N032·A010·DOCX는 통과했다(a005-fb536c95-neighbor.log). G086은 묶음 실행에서 루프백 연결 리셋 오류가 있었으며 단독 재실행 통과(a005-fb536c95-g086-retry.log).
