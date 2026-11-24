# N011 HWP 원본 스타일의 자기 참조와 글꼴 재열기

기준 `87c71f8a34c4b402af26a86a91329b535f77951f`. 공개 `rhwp-wrap::Document::import_paragraph_style`을 합성 HWP 원본에 적용하고 합성 HWP·HWPX 대상에서 따로 저장·재열기한다.

한 스타일만 가져오는 현재 포트는 새 스타일의 다음 스타일을 자신의 새 ID로 설정한다. 이번 정상 범위는 원본부터 다음 스타일이 자신인 경우다. 원본 ID와 가져온 ID가 달라도 자기 참조의 의미가 유지돼야 한다. 다른 스타일을 가리키는 링크는 일반화하지 않았다.

대상에 이미 존재하는 글자·문단 자원을 재사용한다. 재열기에서 일곱 언어별 글꼴 이름·대상 참조 ID, 전체 대상 글꼴 선언 지문, 기존 스타일 목록·다음 링크 및 본문 문단의 기존 스타일 ID를 대조한다. 원본의 재인코딩 바이트를 비교한다. 첫 언어의 글꼴을 대상에 없는 합성 이름으로 바꾼 입력은 거절하고 대상 바이트가 유지되는지 확인한다. 기존 교차 형식 부정 회귀는 손실 위험이 있는 리소스도 별도로 확인한다.

```powershell
& ./build/n011-hwp-style-roundtrip/run-targeted.ps1
& ./build/n011-hwp-style-roundtrip/wrapper-tests.exe cross_format_style_reuses_target_resources_without_ignoring_mismatches --nocapture
```

Windows GNU Rust 1.93.1의 래퍼 시험만 링크했다. 공식 255패치 `14adbbf83c779371` 입력은 기존 검정 기준과 같고, 재사용 아카이브 SHA-256은 `134756000c1ad029202bda237416abede0025e98d150a9f7b3892f48ee07fd8f`다. 링크 시작 전 여유 물리 메모리는 4,846,456 KiB였다. 실제 한글 2024와 새 Win32 UI 시험은 미실행이다. 제품 로직과 메뉴는 변경하지 않았다.

래퍼 표적 두 건 통과. 로그는 `build/n011-hwp-style-roundtrip/targeted.log`와 `build/n011-hwp-style-roundtrip/rejection.log`에 있다.
