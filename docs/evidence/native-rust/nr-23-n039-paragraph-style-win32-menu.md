# NR-23 N039 · 명시 문단 스타일의 Win32 업무 메뉴

기준은 `f2734e6de57a2dc97aa5427df538c9be3c9c6331`이다. 업무 정의의 `본문 스타일 기록`은 현재 일반 본문 문단을 대상으로, 이름이 정확히 일치하는 유일한 `본문` 스타일을 선택한다. `문단 스타일 기록 실행`은 저장된 스키마 11의 ID·이름과 문단 조건을 그대로 사용한다. 검토에는 구역·문단 번호, 스타일 이름과 ID의 변경 전후, 문단 인용이 표시된다. 업무·문서 탭·형식·캐럿·버전과 기록을 승인 뒤 다시 확인한다. 취소와 기록 실패는 편집을 확정하지 않는다.

## 재현

고정 준비 엔진 `51a97fdb577378f1`의 254개 패치 이름 및 SHA-256을 고정 체크아웃과 대조한다. Windows GNU 캐시를 사용해 래퍼·편집기 시험 바이너리를 오프라인 빌드한다. 합성 HWP/HWPX와 폐기용 사용자 프로필을 사용한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-style-menu'
foreach ($test in 'native_paragraph_style_macro_menu_reviews_and_replays',
    'native_business_form_menu_saves_only_approved_new_paths',
    'native_center_paragraph_recipe_replays_with_one_undo',
    'native_master_position_recording_menu_round_trip') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

격리 Win32에서 전후 검토, 기록·재생 취소, 파일 교체 거부 시 기록·문서 버전 보존, 일치 대상 재생, 바뀐 원문 거절, 양형식 별도 사본 재열기와 단일 Undo를 검사한다. 사본 경로는 시험에서 기존 편집기 저장 포트에 전달한다. 별도 기존 양식 메뉴 시험은 승인과 취소, 원본 및 대상 보호와 파일 재열기를 확인한다. 실제 한글 2024, 설치 패키지 및 외부 계정은 사용하지 않는다.


### 고정 기준의 컴파일 제한

`f2734e6d` 자체에서 `UserStyleShortcuts`와 `ReadSelection`이 모두 1637로 선언되어 Windows 바이너리 빌드가 E0081로 실패한다. `build.log`에 원래 실패를 남겼다. 관련 테스트를 별도로 실행하기 위해 격리 빌드 동안에만 `ReadSelection`과 해당 번호 검사의 값을 1699로 바꾸고, 빌드 직후 원본 바이트를 복구했다. 이 임시 조정은 후보에 포함하지 않는다. 통합자가 공유 메뉴 ID 충돌을 해결한 기준에서 그대로 재빌드해야 한다.

임시 ID를 적용한 격리 Windows GNU 바이너리에서 위 표적 4개가 모두 통과했다. 작업 트리의 `build/rhwp-wrap/nr23-n039-style-menu/build-isolated.log`와 `run.log`에 결과를 남겼다. 정상 기록과 양식 사본 저장도 성공했고, 권한 오류는 시험이 의도적으로 기록 파일 교체를 막았을 때만 재현했다.
