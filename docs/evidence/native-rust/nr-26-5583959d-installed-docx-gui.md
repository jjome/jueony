# G129 5583959d 정규 GUI의 DOCX 앞–표–뒤 가져오기

main 점검 `31ec6ae3c5376cfc720071fcbc8c2fe961d4bbbc`, 제품 `5583959d36f2cd6f9d95b509210d962016ca5e5a`. 기존 폐기 설치 위치 `build/task17/5583959d/diagnostic/case/Jueony-0.1.0-win-x64`를 공식 키트의 `Package-NativeEditor.ps1 -VerifyDirectory`로 확인했다. 패키지 매니페스트 SHA-256은 `38b082a8753a0631bb33b67429f8d095fd6df46078e65e5ac7163ccfd3838ea2`, GUI는 `8a431355e073372b0667f3fa60d358d5c332cccc45d6fd9114eb928a0b46a858`, CLI는 `48b011480670b8567cf878c1275d8d068c9efbb9da59b474e7149114442bf190`이다. [같은 합성 DOCX의 CLI·섹션 XML 근거](nr-26-5583959d-installed-docx-n016.md)

새 폐기 Known Folder에서 기존 `Use-Document`와 `Select-File`로 실제 메뉴를 실행했다. 원본 DOCX와 빈 HWPX 대상의 Windows 절대 경로를 각각 소유 Shell 창에 입력했다. ‘Word 텍스트 사본 검토’는 요청한 프로세스와 편집기 소유 HWND에 속했고, 원본·대상 경로, 원본 SHA-256과 표 보존 안내가 표시됐다. ‘아니요’로 취소했을 때 한 탭과 출력 부재를 확인했다. 재검토에서 ‘예’를 누르면 새 HWPX 파일과 두 번째 탭이 생겼다.

새 프로세스 PID 8264에서 사본을 재열었다. 최초 PID 6340과 재열기 프로세스는 모두 종료 코드 0이었다. 설치 CLI `inspect`에서 한 쪽에 표 하나와 셀 네 개를 확인했다. GUI 사본은 앞 문단→표→뒤 문단 및 셀 좌표·내용을 이미 대조한 CLI 사본과 바이트 일치했고 SHA-256은 `8b1a3379cba9315cef1697283f271b72379a0aa803712df72de1a0da305855ac`다. 최초 탭 파일과 합성 DOCX 원본·작업 사본은 보존됐다. DOCX SHA-256은 `171810d72b7cbd219aa9870fbde32c7b09892074edbef0a6c747ad475e8ff25a`다.

첫 진단에서는 검토창에 들어간 뒤 목적지에 합성 파일을 만들어 선점시켰다. 승인 후 해당 파일의 바이트는 유지됐고 SHA-256은 `be20b040c74729422f71bb53fce9db6dc8144e833a7695323e04458d3fcfed0e`다. 검수기가 예상한 제목의 오류 창은 찾지 못해 첫 프로세스는 안전 정리됐으며, 거절 UI와 그 프로세스의 정상 종료는 미확인이다. 새 폐기 실행에서 취소·승인·재열기를 다시 확인했다.

로그는 `build/task17/5583959d/` 아래에 있다. `docx-gui-final/run.log` SHA-256 `998f51f578d68c602e62100ce383d7c1547133f531fbb40ae1b132679e3e7c6f`, 첫 진단 `docx-gui/run.log` `372d7a727017bf55ba2a8a7172ddd19489917e72ae349f86aa5107bb89c6da43`. 새 빌드, 외부 Word·실사용 데이터·전역 입력·공용 main·진행표·원격 변경은 없었다.

## 선점 대상과 검토 후 원본 변경

같은 5583959d 설치본의 GUI·매니페스트 지문을 다시 확인했다. 새 폐기 Known Folder에서 두 사례를 각각 새 편집기 프로세스로 실행했다. 실제 검토창의 PID·소유 HWND와 검토 메시지의 대상·원본 SHA-256을 대조했다. 검토창이 열린 뒤 승인 직전에만 파일을 바꿨다.

- 대상 선점(PID 1688)은 소유 편집기의 상태줄에 ‘같은 이름의 파일이 있습니다. 새 파일 이름을 선택하세요.’를 표시했다. 합성 선점 파일 SHA-256은 `be20b040c74729422f71bb53fce9db6dc8144e833a7695323e04458d3fcfed0e`, DOCX 작업 사본은 `171810d72b7cbd219aa9870fbde32c7b09892074edbef0a6c747ad475e8ff25a`로 유지됐다.
- 원본 변경(PID 12532)은 검토 대상 작업 사본만 별도의 정상 합성 DOCX로 교체했다. 소유 편집기의 상태줄에 ‘검토 후 원본이 변경되었습니다. 다시 가져오기를 시작하세요.’를 표시했다. 새 출력은 없었고 교체한 작업 사본 SHA-256 `2de2add49fc510c499e410559f30cb317dc4b5cf4fb835a923651e03bceb126f`이 유지됐다.

두 경우 모두 단일 탭을 유지했고 편집기는 종료 코드 0이었다. 합성 기준 원본과 최초 탭 파일의 지문은 유지됐다. 정규 GUI의 상태줄 거절 경로를 검증했다. 설치 CLI의 이전 해시 거절은 앞서 링크한 별도 근거에 있다.

경로는 `build/task17/5583959d/docx-gui-races/`다. `run.log` SHA-256 `e83c938e853e83ee7449b3a7ed71430912f060ee8823be8a8809d4f8b547b5e7`, `occupied.png` `be6b0f1ca76a3ba082f79850e9817a7d93cf277190b5afba7fdf140a19ad0113`, `changed.png` `29f0ad614ce8bc79b98289e85ffe5ebca771ca37c1e8e35f6fd87b074196f2e6`.
