# NR-25 ea16d34 설치 CLI와 표 채우기 검수

앱과 래퍼의 소스를 `ea16d34ae9464686de13ae5abdfc37cb6a40aa7c`와 대조했다. [기존 Rust 1.93.1 GNU 도구와 로컬 캐시](nr-25-offline-kit.md)를 사용해 `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`을 3분 27초에 완료했다. 기존 키트 생성기를 사용한 출력은 `build/nr25/main-ea16d34/kit`이다. 버전은 `0.1.0-main.ea16d34`, 매니페스트 SHA-256은 `989047d0c54d8dcc7b3e2166396ce2638eba78d5487b762af9eb837f1051d765`다. [빌드 영수증](nr-25-ea16d34/verification-editor-build.json)의 로컬 SHA-256은 `2a8792295edeaaedc5f6a621708cdfea54e4039e510e293b89b17c42099d61a4`다.

## 패키징 스크립트 회귀

`test-package-native-editor.ps1 -ScratchDirectory build/nr25/main-ea16d34/synthetic-package-qa`가 `PASS`였다. 합성 PE로 키트 생성·설치·변조 거부를 확인했다. [합성 패키지 로그](nr-25-ea16d34/synthetic-package-qa.txt)

## 설치 CLI

키트의 설치 스크립트로 별도 로컬 경로에 설치했다. 설치된 `jueony-doc.exe`로 두 쪽짜리 합성 쌍 각각에 `convert <원본> <반대 확장자의 새 경로>`, `inspect <변환본> 1-2`, `audit <변환본> 1-2`를 실행했다. 양방향 변환, 두 쪽 재열기, 감사 범위와 투영 검사 필드를 확인했다. 기존 출력에 다시 변환하면 종료 코드 1이며 출력 해시는 유지됐다. `audit apps/editor-native/tests/fixtures/nested-cell-search.hwpx 1`에서 중첩 셀용 `projected_cell_issues` 필드를 확인했다. 모든 입력 해시가 유지됐다. [설치 CLI 로그](nr-25-ea16d34/cli-qa.txt)

## 폐기 프로필의 설치 GUI

```powershell
./scripts/native-verification/Test-InstalledTableFill.ps1 `
  -BuildRun build/nr25/main-ea16d34 `
  -ScratchDirectory build/nr25/main-ea16d34/gui-reproduction
```

빈 Codex 격리 Known Folder에서 설치 EXE를 열었다. 합성 3행 표의 첫 열에서 F5와 아래 방향키 두 번으로 세 셀을 선택했다. 정수 및 월 단위 날짜 메뉴의 확인 버튼을 눌러 별도 HWPX에 저장했다. 저장본의 셀값은 각각 `007 | 010 | 013`, `2024-01-31 | 2024-02-29 | 2024-03-31`이었다. 합성 GUI 입력과 원본 fixture 해시를 보존했고 정상 종료했다. 첫 시도는 확인창 조작이 시간 초과됐으며 버튼 메시지를 사용한 새 폴더 재시도는 통과했다. [설치 GUI 로그](nr-25-ea16d34/gui-retry.txt)

날짜는 월 단위만 설치 GUI에서 확인했다. 설치 업무 저장은 원자적 파일 교체를 허용하는 외부 폐기 Windows 프로필이 필요하다. 실제 사용자 프로필, 파일 연결 등록, 서명, 외부 배포, 물리적 망 분리는 이번에 검증하지 않았다.
