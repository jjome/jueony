# a3b1c564 Windows 정규 키트와 시험

제품 `a3b1c564223b8fbabe86bf54347937bd2af6b811`, 트리 `d3ec61e8420b655ac8779a8b7f7f808c28fb4399`, tar SHA-256 `fdea9ac99d8fe1c5c84462d8e156f05133955c6a5d59c030bad7ed3819106c88`. 변경 경로 414개 Git 블롭과 공식 Windows GNU 엔진 `2d33cc40da36477e`의 패치 256개, 매니페스트 포함 엔진 파일 2118개를 대조했다. 엔진 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

08 링크 종료 통지 뒤 같은 전용 캐시에서 `--offline --locked --jobs 1`로 실행했다. 전체 타깃 릴리스 체크 1분 13초, 정규 lib/bins 3분 21초, 키트 생성 모두 종료 0. 정규 빌드 시작 전 가용 메모리 4,086,492 KiB. 이전 키트와 새 키트의 실행 파일 및 매니페스트를 재대조하고 캐시 소스를 복원했다.

격리 앱을 두 시험 기능으로 한 번 링크했다(5분 06초, 종료 0, 시작 전 5,755,628 KiB). 하니스 `jueony_editor_native-8c20d715f82e02ee.exe` SHA-256 `cd1da4b43d74ec026043de7d237164f7ccc4c7c321385da38ebd7b370757d83b`. G061, N006, N015, N035, B135 다섯 필터를 각각 사설 데스크톱 및 폐기 프로필에서 정확한 이름으로 순차 실행했다. 모두 종료 0. 필터별 이름과 종료 코드는 `isolated-exits.log`, 원시 출력은 `isolated-1.log`부터 `isolated-5.log`까지다.

기본 릴리스 `--test-threads=1` 스위트 종료 0. Cargo 상위 집계는 69개 실행 타깃과 빈 doc-test에서 671/0/30(통과/실패/기본 제외). 하위 프로세스 통과 9개를 포함한 원시 요약 79행은 680/0/30. 시험 컴파일 16분 27초, 시작 전 5,837,816 KiB.

키트 `build/rhwp-wrap/package-a3b1c564/offline-kit`, 원시 로그는 그 상위 경로. 설치 검수는 별도다.

```text
a4172e021d7384b12d2402d1e04b8e4d084cb0eced815a567a66c1abcf464b1e  jueony-editor-native.exe
f1900b77ada24cc7bb72c3cdc617a23b5a9b508b5f8e2c1ebd897c725efa4973  jueony-doc.exe
f0a6983904e6aa5d7648935dd3acb59d41f6827bdd2e9ff2de67d493bec99341  jueony-workspace.exe
f8b454546adcd00256e515e16365ae8889c3521b2c8b088e4c828f9041a26218  package.json
```
