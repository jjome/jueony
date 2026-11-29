# NR-09 73쪽 현재 배포본 봉인 입력

기준 `05818545e632e61b9b0220bc44f193d4746f61a9`. [기존 73쪽 관측기](nr-09-installed-open-73.ps1)와 [균형 스케줄러](nr-09-open-slot-pair.ps1)는 후보의 전체 Git 커밋과 배포 증거에 기록된 `package.json` SHA-256을 함께 받는다. 기존 `4bde1a73` 기준 키트와 두 합성 문서의 지문은 이전과 같다. 새 경로는 정규 패키지 검증기로 파일 전체, 빌드 증거·엔진·잠금 파일과 Windows x64 실행 파일을 확인하고, 봉인된 빌드 증거의 `sourceCommit`까지 대조한다. 다른 후보나 봉인으로 기존 쌍 결과를 이어갈 수 없다.

```powershell
$common = @{
    OldKit = $oldKit
    NewKit = $candidateKit
    FixtureDirectory = $fixtures
    NewKitCommit = $candidateCommit
    NewKitManifestSha256 = $trustedManifestSha256
}
& ./docs/evidence/native-rust/nr-09-installed-open-73.ps1 @common -PortableE2b459cd -FingerprintsOnly
# 실제 실행은 매 쌍 새 폐기 Known Folder와 기존 연속 호스트 표본이 갖춰진 뒤 진행한다.
& ./docs/evidence/native-rust/nr-09-open-slot-pair.ps1 @common -Output $freshOutput -HostLog $hostLog
```

`NewKit`은 `package` 하위 디렉터리가 있는 정규 키트 경로다. 해시는 실행할 폴더에서 새로 계산해 승인하는 값이 아니라 배포 빌드가 별도로 기록해 둔 값이다. 이전의 이름 고정 모드와 `-SyntheticScheduling`도 그대로 동작한다.

## 확인한 범위

로컬의 기존 `4bde1a73` 및 `a43c59f9` 배포 ZIP을 폐기 경로에 풀어, 고정 모드와 새 봉인 모드에서 73쪽 입력 두 개와 패키지 지문 검사를 모두 통과했다. 잘못된 커밋, 잘못된 매니페스트 지문, 변조한 후보 실행 파일, 봉인이 다른 쌍 재개는 각각 종료 1이었다. 균형 스케줄러의 합성 재시도 검사도 통과했다. 앱 프로세스·사용자 창은 시작하지 않았다. 봉인 양성 및 실행 파일 변조 대조는 `build/nr09-full-seal-a87b8a4326464b9291b801b261c57a5f`에 보관했다.

## 현재 릴리스의 실행 조건과 비용

현재 2쪽 계측에서 생성된 릴리스 산출물은 콘솔 `editor_baseline.exe`다. 같은 통합 소스의 정규 GUI 키트와 일치하는 `native-build.json`·패키지 봉인은 확인한 배포 출력에 없었다. 기존 기준 GUI와 두 시료는 재사용할 수 있다. 이미 동일 소스로 빌드한 GUI와 배포용 빌드 증거가 인계되면 새 컴파일 없이 [기존 패키지 도구](../../../scripts/Package-NativeEditor.ps1)로 GUI 전용 패키지를 봉인할 수 있다. 없으면 같은 커밋·정규 엔진에서 오프라인 릴리스 GUI `--bin jueony-editor-native` 한 번의 빌드·링크, 빌드 증거 및 패키지 작성이 필요하다. CLI 두 개와 전체 키트 재빌드는 이 관측에 필요하지 않다. 참고로 이번 같은 소스의 격리 캐시 릴리스 예제 빌드는 25분 25초였으며, GUI 빌드 시간은 계측하지 않았다.

이후 실제 비교에는 기존과 같이 두 형식의 첫 관측·예열과 균형 웜 12쌍이 필요하다. 무효·누락이 없어도 폐기 프로필 16개를 사용하며, 기존 스케줄러의 공통 실행 상한은 10분이다. 인쇄 컴파일이 끝나고 기존 저부하 관측과 폐기 환경이 준비될 때까지 현재 배포본의 73쪽 결과는 미계측이다.
