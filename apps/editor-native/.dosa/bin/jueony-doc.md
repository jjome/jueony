# HWP·HWPX 검사 및 PDF 명령줄 도구

이 문서는 [Windows 명령줄 도구](../../src/bin/jueony-doc.rs)에 대응한다. 편집기와 같은 문서 파사드로 HWP·HWPX를 열어 구조를 조회하거나 새 PDF를 만든다. [편집기 파사드](../jueony.md) · [PDF 새 파일 저장](../adapters/pdf_file.md)

## 자기 계약과 사용 계약

```text
jueony-doc inspect <source.hwp|source.hwpx> [page|first-last]
jueony-doc export-pdf <source.hwp|source.hwpx> <new-target.pdf> [page|first-last]
jueony-doc --help
```

- 쪽 번호는 1부터 센다. 연속 범위는 양 끝을 포함한다. 시작값 0, 역순, 문서 밖 번호 및 인수 반복은 오류다. 상대 경로는 명령을 실행한 폴더를 기준으로 해석한다.
- `inspect`는 표준 출력에 `format`과 `page_count`를 담은 JSON을 기록한다. 쪽을 지정하면 `pages`에 각 쪽 번호, DIP 너비·높이, 표와 셀 개수를 추가한다. 출력 필드는 문서 본문과 경로를 포함하지 않는다.
- `export-pdf`는 선택한 쪽 또는 전체 쪽을 새 PDF에 기록한다. 결과 JSON은 원본 형식, 전체 쪽 수 및 출력 원본 범위를 보고한다. 같은 이름의 파일이 있는 경우 생성 오류를 반환하고 기존 데이터를 보존한다.
- 도움말과 성공은 종료 코드 0이다. 명령·경로 인수·쪽 범위 오류는 2이며 열기, 출력 또는 파일 기록 실패는 1이다. 진단은 표준 오류와 고정된 오류 값으로 전달한다.

## 로컬 IPR

1. 명령, 형식과 범위를 검사하고 공유 파사드로 원본을 연다.
2. 검사 명령에서는 전체 쪽 수 또는 선택한 범위의 배치만 가져와 정해진 JSON 항목을 만든다.
3. 출력 명령에서는 기존 PDF 생성·검증 파사드에 선택 범위와 새 경로를 넘긴다. 결과가 확인되면 원본 범위와 출력 개수를 보고한다.

Windows 검증은 실제 HWP와 HWPX를 작성해 기본 검사와 쪽 배치, 선택 및 전체 PDF 내보내기를 확인한다. Windows PDF 파서로 생성된 파일의 쪽 수를 다시 검사하고 범위 오류, 재출력 거부 및 원본 바이트 보존을 확인한다.
