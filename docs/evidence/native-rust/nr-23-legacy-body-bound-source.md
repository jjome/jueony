# NR-23 R11/N039 레거시 본문 치환의 원본 확인

기준은 `a5accd6818c1192a895b07d2a7edf018080821b1`이다. 저장된 v1 치환 정의는 기존 변수 해석과 승인 절차를 거친다. Windows에서 실제 치환이 있는 경우 `ApprovedMacro::apply`가 활성 문서와 리비전, 일치 문맥을 확인한 뒤 기존 Windows 파일 바인딩을 검증한다. 외부에서 바뀌거나 원본을 읽을 수 없으면 편집 전에 중단한다. 미저장 문서와 변경 건수가 0인 미리보기의 동작은 유지한다.

기존 양형식 v1 회귀에 검토 후 외부 원본 변경, 활성 문서 바이트 및 Undo 보존, 외부 작성 내용과 레거시 정의·기록 바이트 확인을 추가했다. Windows GNU `rustc --emit=metadata --test`는 오프라인 캐시로 종료 0, 경고 3건이었다. 작업트리 `build/rhwp-wrap/nr23-legacy-replay/check.ps1`과 `check.log`에 명령과 결과가 있다. 같은 캐시의 Windows 라이브러리 테스트 러너로 `lib-tests.exe --exact macro_store::tests::r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats --nocapture`를 실행했다. HWP/HWPX를 모두 포함하는 표적 1개가 1.22초에 통과했다. 같은 폴더의 `run.ps1`, `link.log`, `run.log`에 재현 명령과 실행 결과를 보관했다. 실제 Win32 UI 검수는 미실행이다.

공통 수정 금지 모델 연동은 기존 Win32 본문 반복 치환의 `Preview::apply_macro`에서 승인 뒤 활성 탭과 경로를 다시 확인하는 변경 경계를 사용해야 한다. 파일과 상위 폴더 보호 상태는 실제 변경 직전에 평가해야 한다. 이 후보는 바인딩 변경만 검증하므로 보호 상태 판단은 공용 모델과 연결할 때 추가한다.
