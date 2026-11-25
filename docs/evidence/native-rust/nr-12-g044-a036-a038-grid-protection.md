# NR-12 G044 A036·A037·A038 평면 표 승인 보호

기준 `d980791825197a28503360f679bc0352cba70ae5`. 기존 A036 단순 열 삽입, A037 빈 행 삭제, A038 빈 열 삭제에 A035의 보호를 적용한다. 요청 준비와 편집 확인 전후에는 현재 탭 및 업무 보호를 검사한다. 승인 포트는 편집기·문서 개정·쪽·셀과 기존 파일 바인딩을 검증한 뒤 읽기 전용 파일 속성을 확인한다. A035도 같은 속성 검사를 재사용하며 이미 검증한 경로에서 메타데이터만 읽는다. 기존 메뉴와 슬롯 0 도구를 사용한다.

합성 HWP와 HWPX에서 전송 전 읽기 전용, 요청 진행 중 읽기 전용 전환 및 업무 보호, 같은 바이트의 다른 파일로 교체, 모델 좌표 주입을 시험한다. 읽기 전용 전환과 파일 교체는 편집 확인에서 적용을 선택한다. 업무 보호는 응답이 돌아올 때 확인창을 열기 전에 차단한다. 거절 후 개정, 미저장 상태, 원본 바이트 및 Undo를 대조하고, 정상 승인 후 동형식 사본을 재열어 격자·이웃 내용과 단일 Undo를 확인한다.

## 재현

준비 엔진 `2d33cc40da36477e` (256패치), Windows GNU Rust 1.93.1과 기존 오프라인 캐시를 사용한다. [기존 오프라인 Win32 빌드 명령](nr-12-g123-g044-b03e1ca7.md#재현)으로 테스트 바이너리를 만든다. 폐기용 프로필과 합성 localhost 응답으로 다음 필터를 각각 `--test-threads=1 --nocapture`로 실행한다.

- `native_openai_a036_simple_column_menu`
- `native_openai_a037_empty_row_delete_menu`
- `native_openai_a038_empty_column_delete_menu`
- `native_openai_a035_simple_row_menu`

다른 표 Agent, 셀 서식·레시피·표 나누기, 시스템 ACL, 정규 설치본, 한글 2024와 외부 모델은 이 검사의 범위 밖이다.

## 결과

오프라인 빌드와 네 Win32 표적이 모두 종료 코드 0을 반환했다. A036·A037·A038 각각에서 원본 바이트 및 Undo 보존을 확인한 새 보호 사례가 형식별 4건씩 통과했다. 두 형식의 좌표 주입 거절과 정상 승인·사본 재열기·Undo, 기존 A035 회귀도 통과했다.

테스트 바이너리 SHA-256은 `4ab0d44929084a0c8cc86be9e8512d469c4742bcc07fae574be1d2bc777823cf`이다. 로그는 `build/rhwp-wrap/a031-a032`에 있다.

- `g044-grid-build.log` SHA-256 `c0ccbc2108bd17158442e6096fdb377da4d3257f70f85ba0216fe40d2fc93674`
- `g044-grid-native_openai_a035_simple_row_menu.log` SHA-256 `3654f1fdf66c20a9c98578ff52c232cecc1ce269d9d7a32466376bbe3198d9a1`
- `g044-grid-native_openai_a036_simple_column_menu.log` SHA-256 `429914d20a74a0a00bb613fc23a2ab3067a21c34023df61439bbc3c1faffce6c`
- `g044-grid-native_openai_a037_empty_row_delete_menu.log` SHA-256 `1f430d654c6f832653a76c960eb6a8dc75d662ec63087d2209f29cb274684226`
- `g044-grid-native_openai_a038_empty_column_delete_menu.log` SHA-256 `3efaa688ddc5606d14826dea03813657cd3297ab054c3b7072f390426626a350`
