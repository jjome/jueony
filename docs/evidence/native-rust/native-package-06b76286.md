# 06b76286 Windows 정규 키트와 격리 표적

제품 `06b762865e8ad10122893fb82c29383e99b4e4a2`, 트리 `0d24a6f4bbf44de486645b96d37d821f64e5d6cd`, tar SHA-256 `4c0dc65a428ff9cbc90109a23cf8f79c78fb5ed0befae3449be15e975f27b45a`. 변경 경로 463개를 Git 블롭과 대조했다. 공식 256패치 엔진 `2d33cc40da36477e`와 동일 Windows GNU 캐시를 사용했다.

`--offline --locked --jobs 1`로 전체 타깃 릴리스 검사 1분 03초, 정규 앱 및 두 CLI 3분, 키트 생성, 격리 앱 링크 5분 32초 모두 종료 0이었다. 이전 키트와 새 키트 지문을 대조했고 캐시 소스를 복원했다.

격리 하니스 `jueony_editor_native-8c20d715f82e02ee.exe` SHA-256 `56aa8ee98cef1a03d1ce053bf2320e6e0ed2463ecff71dfa937f3cb2405889a5`. 6개 표적을 사설 데스크톱과 별도 폐기 프로필에서 `--exact --include-ignored --test-threads=1`로 순차 실행했다. A021 실제 메뉴, A022 실제 메뉴, A012 번호 생성, A049 preflight, A049 실제 메뉴가 각 1건 통과(종료 0). A049 실제 메뉴는 합성 localhost 시험이다. A021 로컬 도메인은 `preview_agent_header_footer.rs:454:92`의 `Option::unwrap()`에서 None으로 1건 실패(종료 101). 기본 전체 스위트는 추가 링크를 시작하지 않았다.

키트는 `build/rhwp-wrap/package-06b76286/offline-kit`, 표적별 원시 로그는 상위의 `isolated-1.log`부터 `isolated-6.log`다.

```text
0514291ce43613f4e166e120d05218300c49630de3fa71f587b9e35588941da6  jueony-editor-native.exe
c4bafe0055864cdfc1107d804c95cecf0bf374da356909ec36a1550320ff6d91  jueony-doc.exe
c489570710be7d00d49eec5f400e20f0ffc17121c48c3b2eadbf6d950c8f8ac3  jueony-workspace.exe
5ba349f0662e0da644a3acd980e7f73c30e5abe66ae360bd8e8fe04d34386f5e  package.json
```
