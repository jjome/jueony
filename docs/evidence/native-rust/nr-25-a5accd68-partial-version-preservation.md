# NR-25 동일 버전 부분 디렉터리 보존

기준 a5accd6818c1192a895b07d2a7edf018080821b1. 기존 712b8287 오프라인 키트의 페이로드로 검증했다. 폐기 설치 루트에 매니페스트가 없는 동일 버전 폴더를 만들고 기존 공지와 합성 하위 데이터를 배치했다. 설치기는 대상 이름이 이미 존재한다는 이유로 설치를 거절했다. 검수기가 해당 부분 폴더를 별도 위치로 이동한 뒤 같은 패키지로 재시도했으며 설치된 전체 자산 검증, 보존 파일의 SHA-256 비교 및 임시 폴더 미잔류가 통과했다.

~~~powershell
& ./scripts/test-native-editor-partial-version-preservation.ps1 -PackageDirectory $kitPayload -ExpectedManifestSha256 307e7f190e5b3961705bb2e17c8c0ba0bae457381ca097ed4f3ae7b6aa630918 -ScratchDirectory $newScratch
~~~

종료 코드 0, 결과 PASS. 로그는 build/nr25/partial-a5accd68/run.log다. Git 백엔드와 앱 프로필, GUI 실행, 전체 키트 재빌드는 이번 표적 범위 밖이다.
