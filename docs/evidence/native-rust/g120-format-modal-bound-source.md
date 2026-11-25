# G120 글꼴·문단 탭 확인 시 원본 재검증

기준 `add782031191e49775eee024bcbf5f3e86daa7df`. 공통 서식 대상은 기존 문서·선택·탭·업무 범위에 더해 `Preview::view_source`에서 검증한 경로와 내용 지문을 캡처한다. 확인 직전에 같은 포트를 다시 호출한다. 기본 파일 저장 계층은 바이트 해시와 파일 식별자를 함께 읽으므로 같은 바이트의 새 파일도 변경으로 취급한다. `NoFileBinding`은 미저장 문서 상태로 기록하며, 같은 미저장 문서에서는 정상 적용한다.

일반 글꼴과 대표 글꼴 적용·저장 및 문단 탭은 대상 검증을 통과한 뒤에만 해당 편집이나 글꼴 기록을 수행한다. 비활성 데스크톱에서 커서 위치를 읽을 수 없으면 글꼴 팝업의 기준점으로 창 좌표를 사용한다.

## 실행

- `pwsh -NoProfile -File build/g120-format-source-add78203/build.ps1`로 기존 Rust 1.93.1 오프라인 캐시와 현재 래퍼에서 Windows 표적을 빌드했다. 종료 0. `build.log` SHA-256 `5ed7aff3765934c6a9f3816f802368d91585d85e8c26cd087b70d6462557603e`.
- `pwsh -NoProfile -File build/g120-format-source-add78203/test.ps1`에서 `harness.exe --exact window::window_body_font::tests::g120_format_modal_checks_bound_source_and_scope --nocapture --test-threads=1`을 실행했다. 종료 0. `test.log` SHA-256 `a830e58c9f0fb842d634d891c766296e197638efa3d4fc1ac36611543f708db1`.
- 실제 격리 HWND의 글꼴 팝업·문단 탭 입력창을 사용했다. 두 형식, 두 메뉴 각각에서 외부 내용 수정, 바이트가 같은 새 파일 교체, 다른 탭, 같은 탭의 새 저장 경로, 업무 변경, 사용자 취소 및 정상 적용을 실행했다. 거절·취소에서 리비전과 최근 글꼴 저장 바이트가 유지되고 Undo가 추가되지 않았다. 정상 적용은 같은 형식 재열기 및 한 Undo로 검증했다. 별도 미저장 문서에서도 두 메뉴가 적용됐다.

합성 파일과 폐기용 프로필만 사용했다. 실제 한컴 앱, 레거시 중첩 부모·자식 대화상자 및 전체 테스트는 미실행이다.
