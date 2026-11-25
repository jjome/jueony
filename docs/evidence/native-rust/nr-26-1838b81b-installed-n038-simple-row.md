# N038 정규 설치 MacroLibrary 빈 행 기록

제품 `1838b81be81d7c408a754f0ad8958b7fc6fc6cb6`, 트리 `bda53457859cc75f8c76e21beff087262c7095cd`. 작업 01의 검사·빌드·패키지 종료 0을 대조하고 공식 오프라인 키트를 새 폐기 경로 `build/task17/1838b81b/install/Jueony-0.1.0-win-x64`에 설치했다. 패키지 전체 검증과 아래 키트·설치본 지문 대조를 통과했다.

| 파일 | SHA-256 |
| --- | --- |
| 패키지 매니페스트 | `df138f33e19f255c1506088695e27f2fff2653a5309cb02e2841419a7b949260` |
| GUI | `fea2b585be1ed66c77c8b7ac6984ccb08861a6ef749479e1e72a98dac8e68680` |
| 문서 CLI | `8ac44ef595f3822f67acf209693fe1ea7708eba747721736051a997f98b1012d` |
| 업무 CLI | `63a12fc15b1911844cda5f9aecf87ac0ba4a369eefc111b7587595f8ae99e092` |
| 엔진 출처 | `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539` |

빈 폐기 Known Folder에서 이전 엔진 API 합성 `a005-exact-seed.{hwp,hwpx}`와 합성 업무 정의를 사용했다. 실제 MacroLibrary 버튼 653과 편집기가 소유한 ‘표 빈 행 삽입 확인’에서 2×2 → 둘째 행에 빈 행을 삽입한 3×2를 두 형식에서 확인했다. 취소는 기록을 만들지 않았다. 승인 뒤 두 상태줄 모두 **‘반복 치환 정의를 읽거나 저장할 수 없습니다.’**를 표시했다. 자동 업무 기록은 게시되지 않았고, 양형식에서 저장하고 별도 프로세스로 연 승인 사본도 원래 2×2 `AA,AB|BA,BB`였다. 정상 삽입·기록 성공은 확인되지 않았다. 제품 UI에서 정확한 OS 오류 번호는 관찰되지 않았다.

두 결정의 같은 형식 사본을 각각 다른 이름으로 저장해 정규 CLI와 새 GUI에서 재열었다. 편집기 여덟 개 모두 종료 코드 0이었다. 파일 원본과 입력 사본, 업무 상태와 정의의 지문이 유지됐고 기록이 없는 상태도 유지됐다.

재현은 `Verify-NativeInstalledSimpleRowRecording.ps1 -SourceRoot <고정 소스> -InstallDirectory <검증 설치> -EditorSha256 <위 GUI 지문> -FixtureStem <a005-exact-seed 확장자 제외> -ScratchDirectory <새 위치>`를 실행한다. `build/task17/1838b81b/probe.log` SHA-256은 `00fd83b7a66a786f6701187ae789dd45e3ec4b4546215089bc8d0a97c3f639a3`이다. `probe/hwp-approval.png`는 `bc3136fd3048cd6a9e66f24605258c11da668ef2d6ec258abbed59f6c7de1fc4`, `probe/hwpx-approval.png`는 `226582cc9c53ba2068c805b63c6e018f58cd9b9f530a06e2e00035bce839d612`이다.

프로필 경로 우회, 전역 입력, 사용자 설정·공용 캐시·main·진행표·원격 변경, 신규 빌드는 없었다.
