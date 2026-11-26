# NR-26 업무 폴더 통합 검수 코퍼스 1차

기준 제품 소스 `a5accd6818c1192a895b07d2a7edf018080821b1`. 이 검수의 실행 대상은 합성 코퍼스 생성 및 입력 구조다. 제품 소스는 빌드하지 않았다. 기존 06b76286 정규 설치 문서 CLI의 SHA-256 `c4bafe0055864cdfc1107d804c95cecf0bf374da356909ec36a1550320ff6d91`로 검사했다.

~~~powershell
./scripts/Verify-NativeWorkspaceCorpus.ps1 -DocumentCli $verifiedCli `
  -DocumentCliSha256 $verifiedCliSha256 -OutputDirectory $newScratch
~~~

이 실행은 다음 검수자가 사용할 현재 문서·과거 버전 원본, 참조 파일, 빈 경로 및 기대 좌표를 `corpus.json`에 기록한다. HWP와 HWPX는 각각 한 쪽에 2×2 평면 표가 하나 있다. 기존 `narrow-table.hwpx`의 1구역 1쪽 2행 2열에 합성 장비비를 넣고 같은 행의 이름을 `장비비`로 지정했다. 과거와 현재를 각각 CLI로 읽고 대상의 `12,000,000원 → 14,500,000원`, 표 구조, 이웃 셀 값과 두 버전의 서로 다른 해시를 확인했다. HWP 검사에는 별도 HWPX 사본을 사용했다. 초기 후보인 기존 RAG 예산 HWPX는 설치 CLI의 HWP 변환에서 `Document(ContentLoss)`로 거절되어 위치 검증용으로는 변환 가능한 표 시료를 선택했다. 기존 RAG 자료 쌍은 참조 경계에만 사용했다.

| 후속 설치 시나리오 | 실행 기준 | 상태 |
| --- | --- | --- |
| 두 업무·재연결·해제 | A와 B의 작업 루트를 각각 열고, A에 외부 `initial`의 파일을 등록한다. 이 작업 사본만 `relocated`로 이동하고 초기 경로에서 끊김, 새 경로 재연결 후 같은 SHA-256과 인용, 해제 후 검색 제외를 확인한다. B 전용 참조의 검색·인용은 A에서 제외되고 B에서만 확인돼야 한다. | NOT_RUN |
| 결재 제출본·위치 이동 | 형식마다 `submitted`를 현재 파일로 저장하고 이름을 `결재 제출본`으로 붙인 뒤 현재 값으로 편집·저장한다. 다시 연 비교에서 1구역 1쪽 2행 2열의 값과 그 셀 강조를 확인한다. 파일과 버전 해시를 따로 대조하고 대상 탭·업무 변경 뒤 오래된 위치를 재사용하지 못하는지 본다. | NOT_RUN |
| 보호 지연 적용 | 복원이나 편집을 준비한 뒤 직전 단계에서 `working` 상위 폴더를 제품 UI로 보호한다. 변경 거절과 기존 파일·이력 보존, 보호 밖 `allowed-copies`로의 사본 저장을 확인한다. 보호 해제 후 정확한 버전 바이트 복원과 새 이력을 확인한다. | NOT_RUN |

새 스크래치 실행과 형식별 입력 검사가 통과했다. 잘못된 CLI 지문은 출력 폴더를 만들기 전에 거절했고, 기존 출력 경로 재사용을 거절한 뒤 매니페스트의 지문을 다시 확인했다. 실행 원시 로그 `build/task17/a5accd68/corpus-run.log` SHA-256 `acac0487b192e09fc4ff326f35eacc057c0f1303045bd1dacc4b8995493260eb`, 실패 경계 로그 `corpus-guards.log` SHA-256 `3c2010a91884a09f8bb9892bc7323a5b5d8c15aa2c8b683dbb1b2c30dc1624f0`. GUI·실제 제공자·장치·통합 출시 전체는 미실행이다.

## 7942101f Windows 키트 입력 재검사

공식 257패치 ZIP의 SHA-256 `07c6f5062f4e315c333f269ee832ba78bbcfc71f2e3c2718776956aa8e2901a3`을 확인하고 안의 문서 CLI만 별도 작업 폴더에 꺼냈다. CLI SHA-256은 `cfa1ccb51f6a81f55718e5932b6f1c821ab5dd8b78f1bc2e4eac1b16aa7438aa`이다. 위 재현 명령으로 두 형식의 표 위치와 이웃 셀, 참조 원본의 지문을 다시 확인했다. 잘못된 CLI 지문과 기존 출력 폴더는 각각 거절됐고 매니페스트는 보존됐다. `build/nr26-workspace-corpus-7942101f/fixtures/corpus.json` SHA-256은 `f4dd6ee21c9cfde7018953a6ba2e83a4aece57578cff911c87cf389ffa9d481d`이다. 결과 범위는 폐기 가능한 입력 준비와 CLI 구조 검사다. [Windows 키트](nr-25-7942101f-windows-kit.md)
