# NR-22 N035 설치본 두 자료 자동 갱신

근거 기준 `c2ad9ba8d876cb4d03109a69c144db8ed9c43ff8`, 제품 `712b82875b039322459a7eabfe493806d9dd3b45`, 엔진 `2d33cc40da36477e`(256패치). 공식 오프라인 키트 매니페스트 SHA-256 `307e7f190e5b3961705bb2e17c8c0ba0bae457381ca097ed4f3ae7b6aa630918`로 작업트리의 빈 로컬 경로에 설치했다. 설치 GUI SHA-256은 `bf9e508bf6fd4af59be2a14020906fa4d060bc372412b4857a00446be978cc7f`였다. 공식 합성 시료 기록의 해시와 일치한 HWP 101·303 및 HWPX 202를 복사했다. [HWP 지문](nr-25-26b3b61d-installed-n035-hwp-auto-refresh.md) · [HWPX 지문](nr-25-35d8c0c0-installed-n035-auto-refresh.md)

폐기 Known Folder의 업무 한 개에 합성 시료 두 개가 들어 있는 연결 폴더를 명시했다. 실제 설치 편집기에서 두 자료를 선택하고 `갱신근거`를 한 번 검색했다. 같은 검색 창에서 읽기 전용 원문 101·202를 확인하고, 연결 사본 HWP 101만 303으로 교체했다. 이전 원문 버튼이 비활성화된 뒤 정확히 두 건이 돌아왔고, 읽기 전용 원문은 303과 202였다. 10,105ms는 파일 교체부터 두 미리보기 확인까지의 경과 시간이다. 수동 재검색이나 타이머 메시지 주입 없이 확인했다.

인용 승인 전 취소했다. 모델 요청 및 키 창이 나타나지 않았고 편집기는 종료 코드 0을 반환했다. 202의 원본과 연결 사본, 101과 303 시료, 편집기 작업 사본 및 폐기 업무 지문을 대조했다. 실제 제공자 호출·패킷 계측·다른 업무 전환·새 빌드는 수행하지 않았다.

기존 설치 하니스의 `-MixedAutoRefresh` 모드를 아래와 같이 실행한다. `$helper`는 제품 커밋의 `scripts/test-native-editor-portable-install.ps1`이고, `$scratch`와 폐기 Known Folder는 비어 있어야 한다.

```powershell
./scripts/Verify-NativeInstalledLocalMenuEntry.ps1 -PortableTestHelper $helper -InstalledEditor $editor -EditorSha256 bf9e508bf6fd4af59be2a14020906fa4d060bc372412b4857a00446be978cc7f -Documents @($hwp101,$hwpx202) -ScratchDirectory $scratch -SearchText '갱신근거' -SkipSelectionRead -MixedAutoRefresh -RefreshDocuments @($hwp303) -RefreshParagraphs @('갱신근거 수량 101','갱신근거 수량 202','갱신근거 수량 303')
```

작업트리 `build/n035-installed-712b/installed-final.log` SHA-256 `4ae89c15b66e3dbae107d1d778a050b348751d2028b24021545dfa8a6e7b7bca`, `install.json` SHA-256 `d819926af294ddfdf5f08e171b508bdb3b4c7e4692d2abedd9b8438c88de8e7d`.
