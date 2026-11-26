# NR-21 R10/G086 별도 실행 요약 저장 확인

기준 `810506b22de2c3a9d50bf0752f6e874341182806`. 제한 반복 요청이 실제로 시작될 때 현재 업무 채팅의 개정과 스냅샷 파일 증명을 붙인다. 요청 시작은 승인된 기록을 만들거나 파일을 쓰지 않는다. 작업의 완료·취소·부분 실패 후 현재 창이 보여 주는 **실행 요약 저장** 확인만 기록 승인 객체를 만든다. 완료된 생성이 편집 승인 큐에 들어가면 큐를 실제 소비한 결과를 기다린다. 실제 문서 변경, 미변경·취소, 적용 실패를 구분한다. 비교 또는 편집 확인을 취소하면 편집 미적용 요약을 별도로 검토할 수 있다.

별도 저장 확인에는 호출 시작 수, 한도, 생성 종료·편집 결과, 보고된 토큰 또는 미확인 상태만 표시한다. 확인 시작 전에 현재 HWND 소유자·탭·문서 개정·업무 파일을 재확인하고, 응답 뒤에도 같은 경계를 검사한다. 업무 A→B→A는 개정 또는 파일 증명으로 거절한다. 완료·적용 메시지를 재전달해도 창 슬롯을 다시 소비할 수 없다. 기존 스냅샷의 잠금·스키마 1 읽기·스키마 2 원자 갱신 규칙을 재사용한다. 기록 없이 종료한 요청과 편집은 기존 상태를 유지한다.

## 검증 순서

1. 메모리 게이트 해제 후 기존 Windows GNU 1.93.1 및 엔진 `2d33cc40da36477e` 256패치 캐시에서 일반 `--bin jueony-editor-native`, `--test native_g086_activity_store`, 격리 기능 `native-isolated-desktop-tests,model-loopback-tests`의 테스트 앱 메타데이터를 검사한다.
2. 독립 `native_g086_activity_store`를 실행한다. 실행 시작 때 포착한 기록 범위를 업무 왕복 이후 검토 객체로 만들 수 없는 신규 단언과, 이전 JSON 읽기·잠금·동일 바이트 교체·중복·재열기를 확인한다.
3. 조율된 단일 Win32 링크 후 `native_agent_candidate_menu_bounded_calls`를 폐기 프로필의 비활성 데스크톱에서 실행한다. 실제 완료/적용 핸들러와 파일 저장 포트는 실행하며, 별도 기록 확인 답변은 합성 콜백으로 주입한다. 완료·취소·부분 실패 재열기, 기록 거절, 이전 업무로 돌아온 뒤 stale 승인, 진행·오래된 대상·중복 메시지 무기록을 확인한다. 확인창 제목·포커스·기본 거절 버튼의 실제 HWND 검수는 별도다.

현재는 소스 검토와 `git diff --check`만 수행했다. #17 메모리 게이트에 따라 새 rustc, 링크, 런타임을 시작하지 않았다. 실제 모델·사용자 프로필을 사용하지 않았다. 공유 접점은 `window.rs`, `window_agent_review.rs`, `agent_edit_controller.rs`, 업무 저장 포트의 기존 승인 타입이다.

## 고정 후보 a9e333fdc의 독립 파일 검증

#09 R14 종료를 확인하고 경쟁 rustc·Cargo·링커가 모두 종료될 때까지 기다렸다. 기존 256패치 래퍼·의존성 캐시와 폐기 프로필에서 라이브러리와 `native_g086_activity_store`만 순차 컴파일했다. 링크와 테스트는 각 한 스레드로 실행했다. 정확한 소스는 `a9e333fdcea9c7ca6f7fb5971fd6eddcdb2edd29`이다.

```powershell
$env:CARGO_BUILD_JOBS = '1'
$env:RAYON_NUM_THREADS = '1'
pwsh -File build/activity-store/recheck.ps1
```

Windows에서 2건 통과, 실패 0건, 0.11초. `g086_activity_restart_and_single_write`는 스키마 1 읽기, 취소 검토 무쓰기, 스키마 2의 취소·부분 실패·완료 레코드 재열기, 허용 필드 및 원래 채팅 메시지 보존, 중복 단회를 확인했다. `g086_activity_rejects_busy_replaced_and_stale_context`는 잠금·동일 바이트 파일 교체·다른 업무·업무 왕복에서 거절과 파일 바이트 보존을 확인했다. 업무 왕복 전 캡처한 실행 범위로는 별도 검토 객체도 발급되지 않았다.

원시 로그 `build/activity-store/run-a9e333fdc.log` SHA-256 `3F3B912948F32099E2A576D59F8330D92BD0459EBDED778954793E9416E38EC4`. `activity-store.exe` SHA-256 `35B863FB272D4F5BCAABAA62844D6F3B7671BAAA4E7DCB8A5045F8D585FE5EB1`. 창 타입·GUI·모델 표적은 이 실행에서 다루지 않았다.
