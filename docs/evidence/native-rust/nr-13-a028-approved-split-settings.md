# NR-13 A028 · 새 구역 설정을 포함한 나누기 승인

기준 `f794d811d4eb3d6a5773fb843cbc80e689034338`. 편집 서비스의 `preview_section_break_with_settings`는 현재 문서와 캐럿을 묶고 요청한 용지·방향·여백 및 머리말·꼬리말 포함을 같은 형식의 사본에서 시험한다. 사본을 인코딩하고 다시 열어 새 구역 설정을 대조한 뒤, 표시할 값은 승인 객체의 `settings()`로 제공한다. 기존 설정 없는 승인과 메뉴는 기존 경로를 사용한다.

`apply_section_break`는 같은 호스트·개정·캐럿 및 구역 지문을 다시 확인한다. 기존 이력 트랜잭션에서 먼저 나누고 새 구역의 시작 캐럿을 확인한 뒤 요청한 설정만 새 구역에 적용한다. 테두리의 쪽 적용 범위는 상속하고, 요청한 머리말·꼬리말 포함 값은 공통 및 홀짝 슬롯에 동일하게 적용한다. 어느 단계에서든 실패하면 체크포인트를 복원한다. 성공하면 편집 이력 한 건을 만든다.

재현 명령은 `cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_section_break -- --test-threads=1 --nocapture`다. 실제 실행은 기존 고정 엔진 및 문서 이력 산출물을 재사용해 래퍼, 편집 라이브러리와 소형 Windows GNU 표적만 연결했다. 로그는 `build/nr13-a028-settings/windows.log`다.

R10 `split_body_section`의 기존 무옵션 요청과 Win32 메뉴는 그대로 동작한다. 이번 제품 포트는 옵션을 받을 수 있으며, R10 입력 스키마와 Win32 입력·확인창에 옵션을 표시하고 이 포트를 호출하는 단계는 후속이다. 실제 HWND, 공급자, 독립 한글, 전체 앱 링크는 미실행이다.

초기 windows.log의 링크는 메모리 보호 기준으로 보류됐다. 회복 후 기존 라이브러리를 재사용해 windows-final.log에서 양형식 새 설정과 기존 옵션 없는 기본 나누기 표적 2개가 통과했다. 새 구역만의 가로 방향·위 여백·포함 정책, 기존 이웃 용지와 쪽, 무효 설정과 취소·다른 캐럿 거절, 한 번 Undo/Redo의 바이트 일치를 확인했다.
