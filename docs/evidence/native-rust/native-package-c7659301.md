# c7659301 Windows 키트와 표적 시험

제품 `c76593013ef699c66c6ce575d895b91187387525`, 트리 `44929c40016027c0e01103c8dbbb7a57e15ca674`, tar SHA-256 `eae2d96c0d18a63bf378a972c5a405bf93e5e8ed679e5dbae1b8be4515844b13`. 변경 경로 444개를 Git 블롭과 대조했다. 256패치 엔진 `2d33cc40da36477e` 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

기존 Windows GNU 캐시에서 `--offline --locked --jobs 1`로 전체 타깃 체크 1분 05초, 정규 lib/bins 4분 37초, 설치 키트 생성이 모두 종료 0. 이전 a3b1c564의 키트 지문은 일치했고 캐시 소스를 복원했다. 키트는 `build/rhwp-wrap/package-c7659301/offline-kit`에 있다.

격리 앱 하니스 1회 링크는 7분, 종료 0. 하니스 `jueony_editor_native-8c20d715f82e02ee.exe` SHA-256 `7d088f77c441dee0341f026ab8b89b3ac8dcccb8239d23533ca4d4879c194915`. G079, A021 실제 메뉴, N045, G127 취소·승인과 재열기 표적 모두 통과. G079와 N045의 기본 제외는 `--ignored`를 명시해 실제 실행했다. A021 로컬 도메인은 `preview_agent_header_footer.rs:361`에서 기존 선언 거절의 `HeaderFooterAlreadyDeclared` 단언이 실패했다. 로그 `extra-3.log`.

정규 Cargo 추가 표적은 공문 붙임 문구 1건과 두 통합 타깃 9건 모두 통과했다. 기본 전체 스위트와 설치 실행은 미실행. 원시 로그는 키트 상위 디렉터리에 있다.

```text
410463a636b9eb7073fc3380d85397c68612befa29f3f686134ca9464dd2bd5f  jueony-editor-native.exe
bf8c0b68d0444700f2f190f4afb4e23403401677e4b2cddb55f2073e0e5d5730  jueony-doc.exe
2b309de495881cefbb00e56dac3a97fe09c224e13510b9708791acf2bdc42c67  jueony-workspace.exe
03b68f4f20aa9f48a74120a845793f02d9229d441c485ac31eefba9396d06813  package.json
```
