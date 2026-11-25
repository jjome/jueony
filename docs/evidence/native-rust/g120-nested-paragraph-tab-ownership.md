# G120 중첩 문단 탭과 구역 기본 간격

기준 `d9bcb86071c86d02075aa1d724c546e568cf53b8`. 레거시 `2a0a60fe9`의 `tab-feature-patches.mjs`에서 자식은 현재 구역 또는 전체 구역의 간격을 독립 스냅샷 작업으로 즉시 편집한다. 같은 값은 스냅샷을 기록하지 않는다. `format-dialog-target-patches.mjs`는 자식 편집의 성공 콜백에서만 부모의 `acceptOwnChange`를 호출한다. 부모 취소는 이미 처리된 자식 스냅샷을 취소하지 않는다. 당시 `verify-format-dialog-target.mjs`는 자식 확인 뒤 부모 적용을 확인했다.

네이티브 문단 탭 창의 `구역 기본 간격…` 버튼은 현재 구역에 한정된 실제 자식 HWND를 연다. 자식 확인 전후에 기존 탭·업무·원본 지문·편집기·선택 및 TSF 보호를 대조한다. 자식 편집에 성공한 경우 반환된 정확한 문서 버전만 부모 검증에 반영한다. 부모가 확인하는 파일·탭·업무·선택은 처음의 값이다. 독립 구역 기본 탭 메뉴는 같은 기존 편집 포트를 계속 사용한다.

두 창에서 각각 실제 변경을 승인하면 자식 변경과 부모 변경 순서로 이력 2건이다. 첫 Undo는 문단 탭만 복구하고 다음 Undo는 구역 간격도 복구한다. 부모 취소 또는 늦은 외부 변경 이후에는 적용했던 자식 변경만 남는다. 자식을 취소하거나 같은 값을 확인하면 자식 이력은 생기지 않는다. 레거시의 전체 구역 범위와 실제 한컴 앱은 별도 검수 범위다.

## 실행 근거

- `pwsh -NoProfile -File build/g120-nested-tabs-d9bcb860/build.ps1`로 고정 오프라인 캐시를 사용해 래퍼와 Windows 하니스를 빌드했다. 초기 합성 입력의 직접 탭 붙여넣기가 지원되지 않아 일반 본문으로 바꿨다. `relink.ps1` 종료 0. 최종 `relink.log` SHA-256 `9f87f126d6cd462651ca880e3ecf2781f6b4ac7541090db8ae76dfc64e97d977`.
- `pwsh -NoProfile -File build/g120-nested-tabs-d9bcb860/test.ps1`로 `harness.exe --exact window::window_paragraph_tabs::nested_tabs_test::g120_nested_paragraph_tabs_win32_approve_only_owned_change --nocapture --test-threads=1`을 실행했다. 종료 0, 표적 1개 통과. `test.log` SHA-256 `4039b20ba1c3704fd4d697747351a68aa1ee6f9e0d05cccf1846c63533a83ed5`.
- 두 형식에서 각각 중첩 13개와 독립 메뉴 1개를 별도 데스크톱·폐기 프로필의 실제 HWND로 검사했다. 두 창 승인, 창별 취소와 같은 값, 자식 확인 전 선택 변경, 자식 확인 후 선택·문서 리비전·탭·업무·같은 바이트의 파일 교체·TSF 조합·쓰기 잠금을 실행했다. 정확한 이력 수, 순서별 Undo, 원본 바이트와 동형식 저장·재열기를 대조했다. 외부 본문 편집 시에는 자식과 외부 편집만 이력에 있었다. 실제 한컴과 전체 테스트는 미실행이다.
