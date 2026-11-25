# N011 기존 메뉴의 글자 스타일 한 정의 전송

기준 `e74f55679726780fe35ccfbcd34b2488ad2e17ae`. 레거시 `style-package-native.ts`는 글자 스타일만 있는 패키지를 문단 장식 검증에서 분리한다. 글자 스타일 레코드에는 중립 문단 모양 ID 0을 사용하며 본문이나 기존 스타일 참조는 수정하지 않는다. 네이티브는 같은 규칙을 기존 스타일 가져오기 및 사본 내보내기 메뉴에 연결한다. 선택한 글자 스타일 하나만 대상으로 하며, 일치하는 글자 모양·글꼴·글자 테두리 자원을 재사용할 수 있을 때만 추가한다. 기존 문단 모양과 자원은 보존한다.

내보내기는 기존 HWPX 사본 포트를 사용한다. 가져오기는 확인 시 원본 경로의 저장 지문을 재검증하므로 같은 바이트의 다른 파일도 거절한다. 대상은 열린 문서·선택·탭·업무·파일이 처음과 같을 때만 수정한다. 번호 정의와 혼합 패키지 전체 가져오기는 이 경로의 범위 밖이다.

교차 방식의 불일치 진단에서 기본 HWP 글꼴의 `type_info` 한 필드가 HWPX의 동명 글꼴과 다른 사례가 있었다. 이름만 같아서는 재사용하지 않는다. 네 조합은 양형식에서 동일 정의를 가진 합성 자원으로 검증한다.

## 재현

전용 worktree의 `build/n011-character-style-e74f5567`에서 `wrapper.ps1`로 현재 래퍼와 `engine/rhwp-wrap/tests/paragraph_alignment.rs`를 기존 오프라인 Windows GNU 캐시에 링크했다. 폐기 폴더를 만들고 `JUEONY_N011_SYNTHETIC_FIXTURES`를 그 폴더로 지정한 뒤 `wrapper.exe --test-threads=1 --nocapture`를 실행하면 Win32 검증에 쓰는 동일한 합성 원본과 점선 테두리 문서 네 개도 생성된다. 래퍼 4건 통과. `wrapper-test.log` SHA-256 `e80e0e7a925e041c917eaf835a8a52e076109673e4cf389cfeff0967535da50e`.

래퍼 표적은 HWP→HWP, HWP→HWPX, HWPX→HWP, HWPX→HWPX에서 점선 테두리의 실제 저장 유형, 전체 쪽 배치·이웃 문단 보존, 기존 자원 개수, 이름 충돌 및 체크포인트 복원을 검사한다. 실제 사용자 문서, 한컴 앱, 모델 및 전체 앱 회귀는 범위 밖이다.

`build.ps1`과 `relink.ps1`로 같은 캐시의 실제 HWND 하니스를 빌드했다. 최종 링크 종료 코드 0, `relink.log` SHA-256 `27ef97c85c56cda597dea39243516ff5ad0973f1eea1ac83d5bda0743c9f14a2`. `test.ps1`은 별도 데스크톱과 폐기 프로필에서 `harness.exe --exact window::window_body_style::tests::n011_character_transfer_win32_with_dotted_target --ignored --nocapture --test-threads=1`을 실행한다. 종료 코드 0, 표적 1건 통과. `test.log` SHA-256 `34f6b6dfabc849e3f52c167e81f80dbe2bdf5a67b4b8498202a115c03ef0351d`.

HWP·HWPX 원본 각각에서 기존 사본 메뉴와 Win32 저장 선택기로 HWPX 글자 스타일 사본을 만들었다. 네 조합에 대해 기존 가져오기 메뉴에서 취소·이름 충돌·이름 확인 직전 같은 바이트의 원본 교체를 각각 거절하고 정상 확인은 한 리비전만 추가했다. 저장 형식과 같은 사본을 다시 읽어 글자 스타일 정의만 늘었는지, 기존 문단 스타일과 전체 쪽 배치가 같은지, 한 번씩 Undo·Redo할 때 글자 스타일 정의만 돌아가는지 검사했다. 원본과 대상 입력 파일의 바이트는 유지됐다.
