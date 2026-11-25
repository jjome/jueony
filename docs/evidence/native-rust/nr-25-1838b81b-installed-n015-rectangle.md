# NR-18/25/26 N015 정규 설치 사각형 보기 복원

제품 `1838b81be81d7c408a754f0ad8958b7fc6fc6cb6`, 트리 `bda53457859cc75f8c76e21beff087262c7095cd`. 기존 오프라인 키트 폐기 설치에서 매 실행마다 네 파일의 SHA-256을 대조했다.

| 설치 파일 | SHA-256 |
| --- | --- |
| package.json | df138f33e19f255c1506088695e27f2fff2653a5309cb02e2841419a7b949260 |
| jueony-editor-native.exe | fea2b585be1ed66c77c8b7ac6984ccb08861a6ef749479e1e72a98dac8e68680 |
| jueony-doc.exe | 8ac44ef595f3822f67acf209693fe1ea7708eba747721736051a997f98b1012d |
| jueony-workspace.exe | 63a12fc15b1911844cda5f9aecf87ac0ba4a369eefc111b7587595f8ae99e092 |

기존 HWND 사각형 검수의 클릭 방식을 재사용했다. 다중 개체가 포함된 disjoint 시료 대신 고정 제품과 Git blob이 같은 `basic-rectangle.hwpx`의 단일 직계 본문 사각형을 썼다. HWP는 동일 시료를 설치 CLI로 변환했다. 형식마다 비어 있는 별도 폐기 Known Folder에 활성 합성 업무를 시드했다. 실제 설치 GUI에서 쪽 기준 DIP (208,264)를 문서 HWND로 클릭하고 P 메시지를 전달했다. 편집기 소유 **선택 사각형 정보**의 필드 610이 두 형식 모두 `7200, 3600`이었다. 속성창 취소와 편집기 정상 닫기 후 같은 업무와 파일로 별도 PID를 시작했다. 클릭 없이 P를 전달하고 최대 3초 동안 그 PID의 속성창을 확인했다.

| 형식 | 선택 → 재시작 PID | 종료 | 재시작 선택 복원 | 원본 SHA-256 전후 동일 |
| --- | --- | --- | --- | --- |
| HWP | 20484 → 21220 | 0 → 0 | 실패, 속성 HWND 없음 | f7c75bf98388a7b36ac7480d8b836a1056d3ab9f2fea793600e7b732541fe47c |
| HWPX | 16728 → 19592 | 0 → 0 | 실패, 속성 HWND 없음 | 89f1f24160ba93f1590f3dfc8e2b8a2f1010f95653ad2154001fccb76adcd084 |

두 형식 모두 최초 닫기와 재시작 후 닫기에서 `Jueony/ViewPreferences` 아래 문서별 0바이트 잠금 파일 하나만 관찰됐다. JSON 및 스키마 6 게시를 관찰하지 못했다. 두 프로세스의 stdout/stderr는 모두 비어 있었다. 정확 소스의 `DocumentFileSession::persist_view`는 `save_document_rectangle_state`의 성공 시에만 스냅샷을 갱신하고 오류를 표출하지 않는 경로를 갖는다. 이번 관찰로 정확한 내부 오류 단계, OS 오류 번호 또는 권한 원인은 특정할 수 없다. 합성 업무 파일 해시도 전후 동일했다. 다른 업무와 같은 경로의 교체 문서 거절은 정상 게시가 성립하지 않아 미실행이다.

로컬 재현은 작업트리에서 `& build/task17/1838b81b/run-n015.ps1` 및 별도 빈 폐기 프로필에서 `& build/task17/1838b81b/run-n015.ps1 -Hwp`다. 이미 생성된 스크래치 디렉터리는 덮어쓰지 않는다. 같은 루트의 `n015-hwpx.log` SHA-256은 `8c5192a3e11e56919bb009ec1276930d8d5115bd52126c44e05d3bdd8e955648`, `n015-hwp.log`는 `243b94b1533cc715cb8e29250691957fcb2da931567a5a06abeb474064c32e4d`다. `n015-final-hwp`와 `n015-final-hwpx`에 각각 `result.json`, `select.png`, `select-properties.png`, `restart.png`가 있다. 두 속성 캡처의 SHA-256은 `d90a4e647dd4a16c2284652990c914aff2adbedb37209e0c5b0cb76e343cebd8`다.
