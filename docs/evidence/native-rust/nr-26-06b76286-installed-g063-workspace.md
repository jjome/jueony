# NR-26 06b76286 정규 설치 G063 업무 전환 경계

제품 `06b762865e8ad10122893fb82c29383e99b4e4a2`, 트리 `0d24a6f4bbf44de486645b96d37d821f64e5d6cd`. 검사·빌드·키트 종료 0인 공식 키트를 작업트리 아래 새 위치에 설치해 키트와 설치본의 매니페스트 및 세 실행 파일을 대조했다.

| 파일 | SHA-256 |
| --- | --- |
| package.json | 5ba349f0662e0da644a3acd980e7f73c30e5abe66ae360bd8e8fe04d34386f5e |
| jueony-editor-native.exe | 0514291ce43613f4e166e120d05218300c49630de3fa71f587b9e35588941da6 |
| jueony-doc.exe | c4bafe0055864cdfc1107d804c95cecf0bf374da356909ec36a1550320ff6d91 |
| jueony-workspace.exe | c489570710be7d00d49eec5f400e20f0ffc17121c48c3b2eadbf6d950c8f8ac3 |

9cfcb7a 합성 원본·대상 HWPX를 새 스크래치에 복사했다. 새 폐기 Known Folder에는 활성 업무 A와 별도 업무 B를 시드했다. PID 3724에서 원본 표식이 있는 둘째 쪽의 인라인 PNG를 선택하고 1627로 캡처했다. 편집기 소유 Shell에 `Join-Path`로 만든 절대경로를 주어 같은 HWND의 두 번째 HWPX 탭을 열었다. 업무 A에서 1628의 실제 검토창은 원본·대상 파일명을 표시했다. 양성 대조는 이 한 번으로 제한했고 **아니요**로 닫았다.

같은 편집기 HWND 64030040의 **업무 및 채팅** 창(HWND 114755132)에서 B를 선택하고 전환 버튼 306을 실행했다. 상태줄 311은 **업무 저장 데이터를 읽거나 쓸 수 없습니다.**를 표시했다. 저장된 활성 업무는 1(A)에 머물렀고 업무 JSON SHA-256 `36d02daf970792b3e510973c50ec8c818fd34e17e67dd0ffbb428ed22683c802`도 전후 일치했다. stdout/stderr는 비어 있어 내부 단계나 Windows 오류 번호 5는 확인할 수 없었다. 업무 B로 바뀌지 않아 후속 1628은 미실행이다. 제품의 업무 변경 후 붙여넣기 거절은 이번 정규 설치에서 판정하지 않았다.

두 원본과 작업 사본의 지문은 동일했다. 인라인 원본 `fdfbbb4177a9a1fc0dfcd3a136ba60fd555a20068ca6e05e39637c22c0a4d925`, 대상 `326caf07193af8676b9d05a36b45151c537c9a76a5e2469de347712329ee1170`. 소유 업무 창을 닫고 편집기는 정상 종료 코드 0으로 마쳤다. 경로·ACL 우회나 실제 서비스 호출, 새 빌드는 하지 않았다.

`build/task17/06b76286`의 `run-g063.ps1`과 `g063.log`를 보관했다. 로그 SHA-256 `17b1f951064704a051c31eeff924750caf02816f090aa27d6de6503cd0211f36`. `g063/workspace-result.png` SHA-256 `314a66a45d3112a43ea01a66bc8e9ae69cccBaff779ba17dd1d3fb7382d92e25`, `g063/same-workspace.png` `a1c17335cff2194bbaa8e3f351bcfb8487ca84c1c9be499ac8918c5ab8529b8d`.
