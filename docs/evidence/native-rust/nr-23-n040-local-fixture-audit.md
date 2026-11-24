# NR-23 N040 · 로컬 양식 시료 점검 및 사본 회귀

기준은 로컬 main에서 고정한 `c5f29bd830a6a5a2d04ffd04086d6678ef2b3c32`다. `git ls-tree -r --name-only HEAD`로 추적 중인 HWP·HWPX를 점검하고, [검색 코퍼스 README](../../../fixtures/rag-evaluation/README.md)와 [매니페스트](../../../fixtures/rag-evaluation/manifest.json)의 출처와 사용 조건을 대조했다. 예산·사업계획·일정의 고정 HWP·HWPX는 저장소 라이선스를 따르는 합성 검색용 업무 문서다. 앱과 래퍼의 문서 시료는 편집 기능 시험 자료다. 검토한 체크아웃에서 기관에 귀속된 업무 양식으로 출처와 사용 조건이 함께 확인되는 시료는 찾지 못했다.

기존 N040 시험의 `SYN-N040-001` v1을 사용한다. 같은 한 문단 양식을 작업 중 임시 HWP와 HWPX로 각각 생성한다. 현재 업무에 정의를 등록한 뒤 Win32 목록에서 필수 변수 `term`에 합성 값 `검토 완료`를 입력한다. 승인 취소와 경로 선택 취소에는 새 파일이 생기지 않으며, 다른 버전, 변수 누락, 원본과 기존 대상 경로는 거절한다. 승인은 새 이름으로 저장하고 새 탭에서 연다. HWP와 HWPX를 다시 열어 본문을 검증하며 HWPX는 별도 프로세스에서도 재열기를 확인한다. 원본 SHA-256과 기존 대상 바이트를 대조한다. N040 시료의 정의는 다른 업무에 표시되지 않으며, 별도 업무 메뉴 시험에서는 동일 이름의 상이한 치환 정의가 업무마다 올바르게 적용되는지 확인한다.

## 검증 명령

준비 엔진 `51a97fdb577378f1`의 패치 이름과 SHA-256을 체크아웃과 대조한다. 기존 Windows GNU 의존성으로 고정 기준의 래퍼와 앱 시험을 오프라인 빌드한다. 도구 출력과 사용자 프로필은 작업 트리의 `build/rhwp-wrap/nr23-n040-fixture-audit`에 분리한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n040-fixture-audit'
foreach ($test in 'native_business_form_menu_saves_only_approved_new_paths',
    'native_workspace_body_recipes_keep_names_templates_and_values_isolated') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

경로 선택은 대화상자 테스트 포트에서 주입한다. 실제 기관 양식, 기관 정보, 공개 다운로드, 한컴 한글 상호운용을 사용한 검증은 수행하지 않았다.

Windows GNU 오프라인 빌드와 위 Win32 표적 2개가 통과했다. 첫 시험의 HWPX 자식 프로세스 재열기도 통과했다. 출력 증거는 `build/rhwp-wrap/nr23-n040-fixture-audit/build.log`와 `run.log`다. 제품 코드와 시료를 변경하지 않았다.
