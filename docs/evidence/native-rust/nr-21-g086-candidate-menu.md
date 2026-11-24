# NR-21 G086 선택 본문 후보 비교

## 통합 후보

고정 기준 `87e666c8e7d408fb15c926f63af4493b3aa39da8`에 최초 후보 `fc0d357c`를 이식했다. 기준에서 1701은 N013 기관 스타일 미리보기의 명령 ID이므로 새 G086에만 1702를 배정했다. A043 1639, A049 1798, N031 1700 및 N013 1701을 유지했다. 기준에 포함된 N039 일반 빌드 수정도 유지했다.

Win32 하니스는 위와 동일한 255패치 엔진 캐시를 사용했다. 최종 로그와 재링크 스크립트는 작업트리의 `build/rhwp-wrap/n045-app/g086-menu-integrated/final`, 일반 검사 로그는 상위 디렉터리의 `cargo-check-final.log`에 있다.

```powershell
cargo check --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
& $testBinary --ignored native_agent_candidate_menu_winhttp_roundtrip --nocapture --test-threads=1
& $testBinary --ignored native_openai_a043_release_menu --test-threads=1
& $testBinary native_openai_a049_join_release_menu --test-threads=1
& $testBinary n013_native_gallery_preview_is_read_only --test-threads=1
& $testBinary win32_menu_ids_match_only_genuine_menu_commands --test-threads=1
```

일반 Cargo 검사가 통과했다. 격리 Win32 표적 다섯 개도 모두 통과했다. G086은 HWP/HWPX 각각 전송 미승인, N045 불허, 중복, 요청 취소, 오래된 선택, 최종 편집 거절 및 정상 적용을 확인했다. 정상 적용은 한 후보, 같은 형식 사본 재열기, 한 번 Undo를 검증했다. 별도 프로세스의 A043·A049·N013 및 전체 메뉴 ID 매핑도 통과했다. `final/relink.ps1`과 `final/run.ps1`로 캐시에서 같은 표적을 재현할 수 있다.

## 최초 후보

최초 후보 기준은 `36b35b1979d4db95d6d9c50ec99335d3b1907d2c`다. **OpenAI 선택 본문 후보 비교…** 메뉴는 ID 1701이며 지정한 OpenAI `gpt-4.1-mini`와 일반 본문 한 문단의 선택 범위만 사용한다.

전송 검토에는 고정 지시문과 선택 원문이 표시된다. N045 정책이 설정된 경우 공식 목적지·모델과 `prompt`, `selected_body`가 모두 허용돼야 한다. 앱이 전송 전에 선택과 문서 버전을 캡처하고 응답을 받으면 다시 확인한다. 응답은 JSON 문자열 배열로 읽으며 두세 후보를 기존 Win32 비교창과 최종 편집 확인에서 검토한다. 문서에는 승인한 한 후보만 적용된다.

정식 준비 엔진은 `14adbbf83c779371`이다. 255패치 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`, 검수에 재사용한 Cargo 엔진 캐시 SHA-256은 `134756000c1ad029202bda237416abede0025e98d150a9f7b3892f48ee07fd8f`다. Rust 1.93.1 Windows GNU에서 현재 래퍼와 에디터를 다시 링크했다. 재링크 경로는 작업트리의 `build/rhwp-wrap/n045-app/g086-menu-cached/build-harness.ps1`이다. 기준에 포함된 메뉴 ID 보정을 그대로 사용했다.

격리 프로필에서 `native-isolated-desktop-tests,model-loopback-tests`를 켜고 다음 필터를 각각 실행한다.

```powershell
& $testBinary --ignored native_agent_candidate_menu_winhttp_roundtrip --nocapture --test-threads=1
& $testBinary win32_menu_ids_match_only_genuine_menu_commands --test-threads=1
& $testBinary --ignored native_agent_local_candidate_review --test-threads=1
```

WinHTTP 검수는 루프백과 합성 키를 사용한다. HWP/HWPX에서 원문 `zABCDq`의 `ABCD`만 전송 대상으로 선택한다. 실제 공급자 요청, 운영 키 및 기관 환경은 검수 범위 밖이다.

## 최초 후보 결과

세 표적 모두 통과했다. WinHTTP 표적은 형식마다 전송 거절, N045의 선택 본문 불허, 중복, 대기 중 취소, 대기 중 선택 변경, 최종 편집 거절과 적용을 확인했다. 두 후보의 비교·거절과 세 후보 중 두 번째 적용을 검수했다. 두 형식 모두 새 사본을 재열어 `z둘째 후보q`를 확인했고 Undo 한 번으로 `zABCDq`가 복구됐다. 추가 Undo는 버전을 바꾸지 않았고 입력 파일 바이트도 유지됐다.

로그는 `build/rhwp-wrap/n045-app/g086-menu-cached`에 있다.

- `native_agent_candidate_menu_winhttp_roundtrip.log` SHA-256 `2f13317508ba8aa4e73ad314f4753cbe58a9249b7cbc7927be0ca82323fb5544`
- `win32_menu_ids_match_only_genuine_menu_commands.log` SHA-256 `e9b9976a5905ea3449db297d7a23e0f6e95c69f8aee5f8fb7b862088993813ad`
- `native_agent_local_candidate_review.log` SHA-256 `1506874921a937cfee126f6fc69d975a784fc51bd5f21be7265953d8d472b422`

고정 기준의 문단 스타일 매크로가 테스트 전용 `Preview::paragraph_snapshot`을 일반 빌드에서 호출해 E0599 및 후속 E0282가 발생했다. 기준 소스에서도 호출과 조건을 확인했다. 검수 때만 해당 메서드와 타입 import의 `#[cfg(test)]`를 해제하니 일반 진입 메타데이터 컴파일이 통과했다. 보정은 원복했다. 관련 로그는 `release-entry.log`와 `release-entry-baseline-workaround.log`다. 보정 없는 일반 릴리스 빌드는 기준 결함으로 남아 있다.
