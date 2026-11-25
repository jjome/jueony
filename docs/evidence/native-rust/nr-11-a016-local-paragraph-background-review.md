# NR-11 A016 현재 문단 단색 배경의 로컬 승인

제품 기준 `fad8fb85bd508628de45911ec1830bfb94c1b95a`. AI 메뉴 `1678`은 기존 일반 본문 배경 명령의 `#RRGGBB` 입력과 색상 파서를 재사용한다. 확인창은 구역·문단·리비전, 적용 전 색상과 새 색상을 표시한다. 입력창과 별도 승인을 거치며 외부 모델 전송은 없다.

공통 승인 컨트롤러가 활성 탭·업무와 현재 캐럿을 확인한다. 검토 객체는 편집기·문서·리비전과 기존 색상을 고정한다. 승인 시 보호 영역과 원본 파일을 다시 확인한다. 같은 형식의 임시 사본에 기존 배경 명령을 실행하고 원하는 색상과 기존 테두리를 확인한 뒤, 저장·재열기 대조가 통과할 때만 라이브 문단에 한 번 적용한다. 인용 편집 `1677`과 실선 테두리 명령의 동작은 유지된다.

`agent_edit_controller::paragraph_background_tests::a016_paragraph_background_require_one_review_and_round_trip`은 합성 HWP와 HWPX에서 확인창 값, 취소, 승인 뒤 모달·IME 차단, 다른 탭·문단, 외부 원본 교체와 낡은 리비전을 대조한다. 승인 사본의 내용·색상·기존 실선·이웃 보존, 한 번 Undo와 원본 바이트를 검사한다.

검증은 Windows GNU Rust 1.93.1과 기존 `2d33cc40da36477e` / 256패치 엔진 캐시를 사용했다. `& ./build/a016/prepare.ps1`로 라이브러리와 타입을 검사한 뒤 `& ./build/a016/run.ps1`로 표적 Windows 앱 테스트 바이너리와 아래 두 검사를 실행했다. 보호 시험의 최초 시료는 표 삽입 위치와 표 소유 문단이 다름을 놓쳤다. 실제 표 소유 문단으로 대상을 바로잡은 뒤 경량 검증과 최종 앱 표적을 모두 통과했다.

- 공통 승인 경계 1건 통과, HWP·HWPX 양형식, 종료 0, 0.49초. `build/a016/roundtrip.log` SHA-256 `d5df964469edab06d56dd30b2f4a4088ea4fd4303b27257da4f3153fc960a2b1`.
- `document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands` 1건 통과, 종료 0. `build/a016/menu.log` SHA-256 `ef95ae03dc45a36e64e638e5e4d3eca2a5414d4972c9f8a6c3f7061c05602224`.
- `& ./build/a016/core.ps1` 경량 검증 1건 통과, 양형식, 종료 0. 로그 `build/a016/core.log`.

실제 메뉴 클릭과 입력·승인 HWND, 설치 키트, 외부 공급자 호출은 이 검수에 포함되지 않는다.
