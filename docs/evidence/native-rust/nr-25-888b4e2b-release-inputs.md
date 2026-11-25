# NR-25 888b4e2b 오프라인 릴리스 준비

고정 소스 888b4e2b20178d80a9b04635527487f28f5a83fc. Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 전용 worktree에 복사한 준비 rhwp 엔진은 2d33cc40da36477e(256패치), 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539다. 기본 로컬 인덱스와 Gitoxide 보조 아카이브를 전용 cargo-home에 복사했다.

기존 Cargo와 rustc가 동시에 실행 중임을 시작 직전 및 재확인에서 관찰했다. 전용 릴리스 실행기는 그 조건에서 빌드 전에 중단했다. 현재 입력에서 Cargo 오프라인 의존 해석과 EXE 세 종의 링크는 아직 확인하지 않았다. 영수증, EXE 해시, 정규 키트 및 포터블 검수 결과는 생성되지 않았다.

~~~powershell
# 고정 checkout 루트에서 다른 릴리스 빌드가 끝난 후 실행
& ./build/nr25/release-888b4e2b/build.ps1
~~~

실행기는 전용 target에서 cargo build --release --locked --offline --jobs 1로 GUI, jueony-doc, jueony-workspace를 빌드하고, 성공한 경우에만 영수증과 키트 및 폐기 경로 설치 검수를 생성한다. 준비 실행기와 중단 로그 build-resume2.log는 build/nr25/release-888b4e2b에 있다.

## 전용 캐시 오프라인 메타데이터

첫 해석은 gix-pack sparse 인덱스 항목이 없어 실패했다(metadata.log). 작업 nr22의 nr22-mixed-888b 캐시에 이미 있는 index와 crate 아카이브를 전용 복사본에 보완했다. 이후 같은 소스의 cargo metadata --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu가 301개 패키지로 성공했다. 이력 어댑터의 해석된 직접 의존에는 gix 0.87.1과 gix-pack 0.74.2가 있다. 결과는 metadata.json, 대기 측정은 wait.log에 기록한다.

## 정규 릴리스와 설치 검수 결과

45초 간격으로 경쟁 작업과 가용 메모리를 기록했다. 03:51:27 KST에 경쟁 프로세스가 없고 5,734,301,696바이트가 가용해 전용 target에서 빌드를 시작했다. `cargo build --release --locked --offline --jobs 1`의 지정 GUI와 CLI 2종이 36분 23초에 모두 완료됐다. 영수증은 `build/nr25/release-888b4e2b/receipt.json`이다.

| 배포 자산 | SHA-256 |
| --- | --- |
| jueony-editor-native.exe | 3d054070d3b9b4af12727f2f4868cc3c89cf3d7e5452680252eb0f04706eae3e |
| jueony-doc.exe | 834bf05bf7a9a8638a423f3ae99cef0947cc6f02d54d5e1b289187c21b1463fc |
| jueony-workspace.exe | 31bd9580371db7a45b8ec21eac40671603fd544068d02727aa1a3606e152f450 |
| NATIVE-GIX-NOTICES.md | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| package.json | af81d7839ba7cca22f442e15294d7cd0f59cf6063edd331f162998e61ea8b9f8 |

정규 출력으로 오프라인 키트를 생성했다. 동일 버전의 합성 부분 설치 보존 및 재시도가 PASS였고 설치된 전체 페이로드 해시를 검증했다. 설치본 jueony-doc inspect가 합성 HWP와 HWPX를 각각 1쪽으로 읽었다. 설치본 jueony-workspace에서 --help와 Test-NativeWorkspaceExport.ps1의 격리 합성 업무 2개 미리보기·가져오기·재검사가 통과했다. 로그 release.log, workspace-smoke.log 및 wait.log는 위 실행기와 같은 폴더에 있다.

폐기용 Known Folder가 확인되지 않아 GUI 창 실행과 프로필 수준의 Git 이력 검증은 미실행이다. GUI 실행 파일 자체는 링크와 패키지·설치 해시를 검증했다.
