# NR-25 60bbf990 Windows 오프라인 키트

검증한 키트와 빌드 영수증은 주 작업 폴더의 `build/nr25/release-60bbf990`에 보존한다. 복사본에서 패키지 매니페스트와 전체 페이로드 해시를 다시 검증했다.

제품 60bbf9906dd7527616fc995d59b880a5834b6f1b. 릴리스 입력 트리는 고정 기준과 동일하다. Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7와 공식 256패치 rhwp 2d33cc40da36477e 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539는 직전 릴리스와 같다.

`build/nr25/release-60bbf990/build.ps1`에서 기존 전용 target과 cargo-home을 재사용해 `cargo build --release --locked --offline --jobs 1`로 GUI·문서 CLI·업무 CLI를 빌드했다. 같은 폴더의 receipt.json, kit, release.log, workspace-smoke.log가 근거다. 이전 21a9bf25 키트는 별도 경로에 보존했다.

포터블 부분 설치 보존·재시도 검사와 설치 페이로드 검증이 통과했다. 설치본 문서 CLI는 합성 HWP·HWPX를 각각 1쪽으로 검수했다. 설치본 업무 CLI는 합성 업무 2개를 미리 보고 폐기 경로에 가져온 뒤 다시 검증했다. GUI는 정규 링크와 설치 지문을 검증했다. 인용 기반 편집과 앱 내 Git 전후 이력의 실제 GUI 실행은 이번 검수 범위 밖이다.

| 자산 | SHA-256 |
| --- | --- |
| package.json | 09b5250b02fe19d471b41c5318359c5589db04de27a0e1e47ec3822adb34f758 |
| NATIVE-GIX-NOTICES.md | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| jueony-doc.exe | 5cf85b0692e4478afb4ec6adcc64613fdc0032ec242766a79d88b33b3025b194 |
| jueony-editor-native.exe | aae8a83136c1ab74a8e1cf7791d0dba7f4bb35effc4d045281ddf8d64b7ed3ee |
| jueony-workspace.exe | b46872fbcc2e7171ed8e80997f583ac12f8a36a3578bb272098175c8275eca85 |

빌드 종료 기록 Finished `release` profile [optimized] target(s) in 3m 14s
