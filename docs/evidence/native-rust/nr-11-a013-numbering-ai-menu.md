# NR-11 A013 일반 AI 메뉴 1662

기준 `9616a81d6db9d867d3b1c3e39d112c979d71f449`. 빈 ID 1662를 사용한다. 기존 1598의 기본 십진 번호 목록·입력 검사와 기존 A013 내부 승인 포트 및 단일 편집을 재사용한다. 1653–1661, 1702, 1801–1803의 기존 매핑을 유지한다.

번호 ID·수준, 문단, 문서·업무 및 리비전은 로컬 승인에 묶인다. N045 전송 동의 직후 고정 지시와 로컬 범위를 다시 확인하고, 일반 OpenAI 메타데이터와 슬롯 0만 사용하는 고정 도구 스키마를 전송한다. 본문과 문단 스타일 이름은 로컬에 있다. 슬롯 0 응답을 받아도 별도 비교 승인 후에만 편집한다. 사본 저장·재열기 검사와 승인 시점의 범위 재검증은 기존 A013 편집 포트를 사용한다.

## 재현

공식 256패치 엔진 `2d33cc40da36477e`와 기존 의존성 캐시를 사용한다. `build/a013-menu/build-targeted.ps1`은 현행 OCR 기능을 포함한 Windows 바인딩, 최신 wrapper와 라이브러리, 좁은 Win32 루프백 하니스와 일반 main/R10 메타데이터를 빌드한다. 첫 실행의 OCR 바인딩 기능 누락은 기존 캐시 구성 차이였다. 제품 manifest·OCR 소스 수정 없이 의존성만 재준비했다.

```powershell
& ./build/a013-menu/build-targeted.ps1
$p = (New-Item -ItemType Directory -Force build/a013-menu/profile).FullName
$env:TEMP = $p
$env:TMP = $p
$env:APPDATA = $p
$env:LOCALAPPDATA = $p
& ./build/a013-menu/harness.exe native_openai_a013_numbering_clone_release_menu --include-ignored --nocapture --test-threads=1
& ./build/a013-menu/harness.exe synthetic_a013_numbering_clone_approval --nocapture --test-threads=1
& ./build/a013-menu/harness.exe win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1
& ./build/a013-menu/harness.exe native_basic_numbering_clone_keeps_source_and_has_one_undo_in_both_formats --include-ignored --nocapture --test-threads=1
```

## 결과

일반 main 및 R10 컨텍스트 경계의 `rustc --emit=metadata`와 로컬 시험 하니스 링크가 종료 코드 0이었다. 링크 전 여유 물리 메모리는 6348408 KiB였다. 시험 필터 5개가 통과했다. 위 4개와 기존 `native_openai_a011_outline_release_menu`다. 1662의 Win32 시험은 HWP·HWPX 각각에서 ID 입력 취소, N045 전송 거절과 미연결, 슬롯 1 거절, 편집 승인 거절, 응답 도착 전 문서 탭 변경, 승인·저장·재열기·1 Undo를 확인했다. 요청에서 고정 입력·슬롯 스키마·일반 메타데이터를 대조했고 본문, 스타일 이름, 업무 이름 및 사용자의 ID:수준 입력이 전송되지 않음을 확인했다.

로그는 `build/a013-menu`에 있으며 각 시험 필터 이름에 `.log`를 붙였다. `build.log` SHA-256 `54882d36cecf00317defaf30a2f1c4b25004484629f0e173438b386ce4dcaa24`. 1662 루프백 로그 SHA-256 `5364e60de88d2ebe9cb72d95a953f5cf9ef281a9db133d5ce5a34bb1bafa9c7d`. R10 실행, 일반 제품 링크, 전체 Cargo 검사, 외부 모델 및 운영 프로필은 미실행이다.
