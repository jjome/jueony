# NR-24 N045 인용 정책 표적의 검색 게시 대기

기준 `ff58384e77d12452df163a687cb9a23626c463a1`. 앞선 a3b1c564 증거와 같은 읽기 전용 EXE `jueony_editor_native-8c20d715f82e02ee.exe`, SHA-256 `cd1da4b43d74ec026043de7d237164f7ccc4c7c321385da38ebd7b370757d83b`를 비활성 데스크톱에서 다시 실행했다. 전체 이름은 `--list`에서 얻어 각 표적을 `--exact --include-ignored --test-threads=1 --nocapture`로 분리했다.

### 실패 순서

1. 합성 선택기는 연결 문서 목록(103)에서 첫 HWPX 한 개를 선택하고 확인(IDOK)을 보낸다. 인용 선택 창에서 질문 `점검 일정`을 검색(115)한다. Gemini 분기는 리터럴 검색(108)이다.
2. 연결 HWP/HWPX의 `select_workspace_citation`은 항상 `BackgroundSearch`를 붙인다. 검색 명령에서 기존 목록을 지우고 검색 작업자를 시작한 뒤 반환한다. 결과 목록 109는 이후 실제 창의 검색 완료 타이머 1이 결과를 가져오고 세대 및 저장소 범위와 원본을 확인한 후에 게시된다. 폐기·세대 불일치·게시 실패 경로는 선택할 행을 생성하지 않는다.
3. 기존 테스트는 검색 명령을 보낸 같은 콜백에서 목록 개수를 확인한다. 첫 질문 분기에서 요구하는 1개 행이 게시되기 전이라 빈 목록을 실패로 처리하고 `WM_CLOSE`를 건다. 인용 선택이 취소되면 `start_model_request`의 자료 선택 분기가 돌아오므로 이후 모델 요청 창이 호출되지 않는다. 재현 로그의 관찰값 `None` 대 `synthetic-reference-policy`와 일치한다. 로그는 정확한 목록 수를 출력하지 않아 그 수치 자체는 소스 순서로 판정했다.
4. 인용 확정(IDOK)은 현재 질의와 목록의 정확한 행, 로컬 미리보기 및 인용 바인딩을 필요로 한다. 후속 모델 입력과 전송 확인 뒤 N045가 구성 파일을 읽고 분류를 검증하며, 인용 전송 창에서 다시 동의를 받는다. 이 실패는 그 단계에 이르기 전이다. 이번 실행은 이 합성 질의의 최종 순위·정확 인용 범위·해시 또는 실제 정책 허용 시 payload를 검증하지 못했다.

### 독립 수정 후보와 실제 검증 범위

N045 테스트만 기존 Win32 드라이버의 별도 타이머를 사용한다. 검색 명령을 한 번 보내고 메시지 루프에 제어를 반환한 뒤 첫 목록 게시를 최대 5초 기다린다. 대기 후 기존 행 개수·이름·위치·선택·원문 및 승인 ID 검사를 그대로 수행한다. 타이머는 확인/실패 처리 전에 정리된다. 실패하면 관측한 행 개수와 상태를 출력한다. 제품 검색·파일 처리·정책·승인 규칙에는 변경이 없다.

기존 EXE의 검색 취소/창 파괴와 별도 질문 순위 표적은 통과했고, 대상 N045 표적은 종료 101을 다시 재현했다. 새 드라이버는 기존 Windows 바인딩으로 `rustc --emit metadata`가 통과했다. 앱 링크와 수정 후보의 실제 모달/WinHTTP 재실행은 대기 중이다. 실제 공급자·문서·계정은 사용하지 않았다.

로그는 전용 작업 트리의 `build/rhwp-wrap/n045-app/a3b1c564-read/reference-controls`에 있다. 통합 `results.log` SHA-256은 `c1aa6aa6752d97dc7fe8da7fc3c71feaebbea2c4024af73fd598d6356c07a721`이다.

```text
linked_worker_dialog_does_not_publish_after_query_change_or_destroy exit=0 stdout=0F48EC78FD1F76A2B45F82E6D68CC1316222E592CF1098179359477E6877ADFF stderr=E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855
linked_question_ranks_explicit_editions_and_expires_superseded_generations exit=0 stdout=3BCCAFAB30ACF46FBB030C6F9646699DE54BFC872425777BB1601AA295EB7231 stderr=E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855
native_reference_content_remains_data_under_institution_policy exit=101 stdout=8B4B6AFF66022CEBF957F4AA27FE368D753281A74CC2C7603AE26D60EB3AA6B8 stderr=0B8F3E1C6A48EB19C66984D19DF69B7B5E90DCB0AE7B42D4BC8A06594C82288A
```
