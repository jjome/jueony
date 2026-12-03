# Windows 전체 회귀와 업무 저장소 교체 재시도 (41차) · 2026-12-04

[한글 2024 검수 기록](nr-26-n041-n042-hancom2024-20261204.md) · [진행표](../../native-rust-progress.md)

## 전체 회귀

한글 2024 검수 커밋 `3b8b2f73a`에서 `safe-tests.ps1 -Steps Wrapper,EditorFeatures,EditorDefault`를 실행했다. 툴체인은 Rust 1.93.1 `x86_64-pc-windows-gnu`와 llvm-mingw 20261117이다.

| 단계 | 통과 | 실패 | 제외 | 종료 코드 | 소요 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wrapper | 470 | 0 | 33 | 0 | 5.2분 |
| EditorFeatures | 2,045 | 0 | 463 | 0 | 49.0분 |
| EditorDefault | 1,610 | 1 | 69 | 101 | 17.3분 |

38~40차에서 확인이 필요했던 부모 프로세스의 `0xc0000409` 종료는 이번 실행에서 나타나지 않았다. EditorFeatures는 결과 출력 뒤 정상 종료했다. 이 PC는 AMD Radeon(드라이버 32.0.21036.18)과 RTX 5060 Ti를 함께 쓴다. 한 번 재현되지 않았다고 해결로 보지는 않는다.

## 실패 한 건과 수정

`win32_pdf_reference_dialog`의 `linked_two_file_dialog_does_not_publish_after_query_change_or_destroy`가 업무 전환 저장에서 `PermissionDenied`(OS 오류 5)로 실패했다. 같은 시험을 20번 다시 돌렸을 때는 모두 통과했다.

업무 저장소는 임시 파일을 쓴 뒤 `workspaces.json`을 교체한다. Windows에서는 백신이나 색인기가 대상 파일을 삭제 공유 없이 잠깐 열면 이 교체가 `ERROR_ACCESS_DENIED`로 실패한다. 이전 코드는 다시 시도하지 않았다.

`5b3ad6633`에서 교체가 접근 거부로 실패하면 5ms부터 200ms까지 늘리며 최대 9번 시도하도록 고쳤다. 합계는 약 0.8초다. 쓰기 잠금을 쥔 채 다시 시도하므로 다른 저장자의 상태를 덮어쓰지 않는다. 다른 오류는 바로 반환하고, 잠금이 계속 남아 있으면 이전처럼 오류를 보고하며 메모리 상태도 바꾸지 않는다.

| 확인 | 결과 |
| --- | --- |
| 읽기 공유만 허용한 핸들을 100ms 뒤 닫는 사례 | 저장 성공, 다시 연 상태가 같음 |
| 핸들이 계속 열린 사례 | `PermissionDenied` 보고, 상태 유지 |
| `--lib workspaces::store` | 26 통과, 0 실패 |
| `--test win32_pdf_reference_dialog` | 55 통과, 0 실패, 3 제외 |

## 수정 후 전체 회귀

수정과 기록을 담은 `0515892ea`에서 같은 세 단계를 다시 실행했다. 모두 통과했다.

| 단계 | 통과 | 실패 | 제외 | 종료 코드 | 소요 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wrapper | 470 | 0 | 33 | 0 | 4.7분 |
| EditorFeatures | 2,047 | 0 | 463 | 0 | 48.3분 |
| EditorDefault | 1,613 | 0 | 69 | 0 | 17.3분 |

이번에도 `0xc0000409` 종료는 없었다. 통과 수가 늘어난 것은 저장소 시험 두 건이 기본·기능 묶음에 더해졌기 때문이다(EditorDefault는 직전 실패 한 건 포함 3건 증가).

## 결과 지문

| 기록 | SHA-256 |
| --- | --- |
| 전체 회귀 요약 | `78c647b17aaed2b90b1f1ed60928190de35bbe4e864b72f5e6869d1eec9ff9f7` |
| Wrapper 기록 | `c0097419aed0117b99bce9904e19749ea6c957b4d8d0d417eccd871fad9d1566` |
| EditorFeatures 기록 | `e7e8ae598b35f4afa36e3c4b3c074e659a797e7dbbc23e2c44b0cf3e770b0fb2` |
| EditorDefault 기록 | `27a944f0a1ea907a15bb33bebe9cdb645dea6ce9ab74c572e7289f2f96fbaf37` |
| 저장소 시험 기록 | `2fd89dec7272ac817c3988b8a8f791b50f27391437b162dac11d835d0f83acb9` |
| 참조 대화상자 시험 기록 | `472a9ec6f6ffed64b1a13fd236d98c608678cf6b913d446f446494dfc07b51fe` |
| 수정 후 전체 회귀 요약 | `13dfb8f54f03ade89d68f5c6844ece06bd748a04bbd9cc8cb990748f0532d908` |
| 수정 후 Wrapper 기록 | `7379a0bd5558a7447295dadd7665865c3be3d207ffcaba91fd407e16432098e5` |
| 수정 후 EditorFeatures 기록 | `7454580e9b1e344d31d3fbd021912c35b2ea1958ae0c0bc1b88379d2874bf196` |
| 수정 후 EditorDefault 기록 | `eb474698801b0716b6cfb43b4e5b1a9c450fed6b152262c517b389e55574ab7d` |

선별 시험 요약에는 시작 커밋 `3b8b2f73a`가 적혀 있다. 실행 당시 수정은 작업 트리에 있었고, 같은 내용이 `5b3ad6633`으로 커밋됐다.

## 남은 것

- N042: 허용값 승인(검수 책임자)과 같은 프린터의 물리 인쇄 기록.
- 실제 계정(N024~N028), 기관 지급 PC와 허용 서버(N045), 화면 읽기 프로그램과 여러 DPI 모니터(N020·N021·N023), 로컬 모델(N037)은 이 PC에서 확인할 수 없다.
- N042의 위치 차이는 줄 캐시 모순이 아니라 글 앞 개체 앵커 문단의 높이를 0으로 두는 엔진의 의도적 완화(#2019)에서 생긴다([진단](nr-26-n041-n042-hancom2024-20261204.md#등록할-결함)). 한글 대조 코퍼스로 회귀를 재며 다시 설계해야 해 고치지 않았다.
