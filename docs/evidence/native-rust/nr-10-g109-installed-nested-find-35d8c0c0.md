# NR-10 G109 설치본의 중첩 셀 찾기와 단일 교체

기준 `35d8c0c0268be05586946bdc22305e680172037d`. 엔진 `2d33cc40da36477e`, 패치 256개와 매니페스트 `890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb`의 지정 `package-35d8c0c0/offline-kit`을 사용했다. 정규 설치 스크립트가 매니페스트의 파일을 검증했고, 앱과 CLI는 폐기 경로의 설치본을 사용했다. `nested-cell-search.hwpx`를 복사하고 같은 키트의 CLI로 HWP 입력을 만들었다.

두 형식에서 정규 `본문 찾기` 메뉴와 중첩 셀 범위로 `한`을 입력하고 실제 Win32 방향 제어로 다음·다음·이전을 호출했다. `본문 바꾸기`에서 중첩 범위를 다시 지정하고 첫 찾기 뒤 한 건만 바꿨다. 원래 중첩 깊이 2의 `한📝한`이 `검수표식📝한`이 됐고 인접 같은 문구, 보호 셀 `보호 한`, 다른 본문, 표·셀 주소와 병합 폭이 유지됐다. 탐색 단계의 화면 강조 위치는 별도로 채집하지 않았다. 바뀐 위치는 저장 사본에서 확인했다.

각 사본을 새 편집기에서 다시 열었다. 편집 프로세스에서 실행 취소를 한 번 호출해 별도 사본으로 저장했고 본문과 표 구조가 원래 상태로 돌아왔다. HWP는 정규 CLI로 HWPX 비교용 사본을 만들어 세 결과의 본문과 중첩 구조를 대조했다. 입력 원본 두 개와 저장소의 합성 시료 SHA-256은 유지됐다. 편집 및 재열기 프로세스는 모두 정규 종료 코드 0이었다.

| 형식 | 원본 SHA-256 | 편집 사본 SHA-256 | Undo 사본 SHA-256 |
| --- | --- | --- | --- |
| HWPX | `48118d8afbc573274e1bf8e7c2407f233c13d4d024886c33758d66227a257565` | `61615a9ca510df37489038891f908b0c8b15291fb1e9c5452a1930ccd6cb9d45` | `f0fdc190202f08c768ad418b02111cab3a9e92a4524b17c86a5282fac80bdb5c` |
| HWP | `c9e42a200c678f82e3caaea16ba1daa4db59d571a6e8beb99b45405a57e0dfa2` | `66e1204d2a787a0ee941fa00c75628a493b06572ebf8819371b21733c6dd10d4` | `b82af4e432a6309b606099f187d1a6a66f44ad081aaad1d80d98e8a59da031e3` |

```powershell
& ./scripts/native-verification/Test-InstalledG109NestedFind.ps1 -Kit $verifiedKit -ScratchDirectory $newScratch
```

실행 결과는 `build/g109-installed/run/result.json`에 있다. 하니스는 빈 격리 Known Folder를 확인한다. 새 정규 빌드, 사용자 문서, 공유 클립보드, 한컴과 외부 통신은 사용 범위 밖이다.
