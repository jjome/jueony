# NR-12 G044 대표 표 Agent 보호

기준 `d29d4bf19e0c00de73eb08b1bc4212efc855a8c8`. A035 빈 행 삽입을 실제 Win32 메뉴와 합성 OpenAI WinHTTP에서 실행한다. 기존 슬롯 0 계약과 격리 사본 검사를 사용한다. A035 승인 포트에 Windows 파일의 읽기 전용 속성을 준비·실제 적용 시 확인하도록 하고, 창에서는 업무 보호 상태를 요청 준비와 편집 승인 직전·직후 다시 확인한다.

HWP와 HWPX에서 잠긴 표와 보호 이웃 셀을 엔진 직접 행 삽입 및 Agent 진입에서 차단한다. 파일의 읽기 전용 속성은 전송 전과 전송 후에 각각 설정한다. 전송 후 같은 바이트의 다른 파일로 교체하거나 합성 업무에서 파일을 보호하는 경우도 시험한다. 거절은 문서 개정·Undo·원본 바이트를 대조한다. 정상 승인은 같은 형식의 사본을 재열어 이웃 셀과 격자를 비교하고 한 번 Undo한다.

## 재현

준비 엔진 `2d33cc40da36477e` (256패치), Windows GNU Rust 1.93.1, 오프라인 캐시와 폐기용 프로필을 사용한다. 사용자 파일과 시스템 ACL은 건드리지 않는다. [기존 오프라인 Win32 빌드 명령](nr-12-g123-g044-b03e1ca7.md#재현)으로 테스트 바이너리를 생성하고 `native_openai_a035_simple_row_menu`, `native_openai_a036_simple_column_menu`, `native_openai_a031_blank_table_menu`, `g068_readable_recovery_bytes_do_not_verify_the_new_edit` 필터를 각각 `--test-threads=1 --nocapture`로 실행한다. A031 표적에는 `--ignored`를 추가한다. R10은 같은 Cargo 옵션에서 `--bin jueony-editor-native`를 `--test native_r10_context_boundary`로 바꿔 실행한다.

R10에서는 두 격리/loopback 기능 플래그를 빼야 통합 검사가 실행된다. 모든 표 Agent의 보호 동등성, OS ACL 변경 및 정규 설치본·실제 모델·한글 2024 검수는 범위 밖이다.

## Win32 결과

오프라인 빌드와 A035 행·A036 열·A031 새 표·G068 복구 초안 표적이 종료 코드 0을 반환했다. A035는 HWP/HWPX 각각에서 신규 보호 시나리오 6개와 기존 정상 승인·재열기·Undo를 확인했다. 테스트 바이너리 SHA-256은 `c3c4419b4c26e42d5cb13b4e43ca8b37f98d2ef56947ab365d3c7f2c4da7ca26`이다. 로그는 `build/rhwp-wrap/a031-a032`에 있다.

- `g044-agent-final-build.log` SHA-256 `8de888a450a33bcdf812a965ee42cd7764f81fbf77b1552748486b4f33e1d70e`
- `g044-native_openai_a035_simple_row_menu-final.log` SHA-256 `741e447e8f74c2f3e3ec9c1fb8784457596059b5f54e364f77190f41f87c05d3`
- `g044-native_openai_a036_simple_column_menu-final.log` SHA-256 `dfaa42f6524f398d615a684b218077db9a7941c398e60fba6a12a5f4ca682bd9`
- `g044-a031-targeted.log` SHA-256 `e7bf733b98ae435949d9aff40f863f814fe175b2ab0711a7c00114ac80bf6feb`
- `g044-g068_readable_recovery_bytes_do_not_verify_the_new_edit-final.log` SHA-256 `a7350f4480ad7f02f6e6d432bda579d5f4cea0be82d716b9851adf928bf701af`
- 일반 기능 설정의 R10 통합 검사 69건 통과. `g044-r10-final.log` SHA-256 `d37b9ec371f910d81306aa2a27e98fc7590c5d85f95f7864b12cd2eca35a97b5`
