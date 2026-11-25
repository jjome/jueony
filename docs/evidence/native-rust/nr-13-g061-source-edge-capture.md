# NR-13 G061 · 첫 쪽과 마지막 쪽을 원본으로 캡처

기준 `c62476ae`. 원본 용지 유지 붙이기의 읽기 전용 원본 검사에는 기존 완결 일반 본문 소유 판정을 재사용한다. HWP·HWPX로 열린 동일 형식 문서가 대상이며, 원본은 2~32쪽이다. 한 쪽짜리 원본은 거절한다. 기존 쪽 삭제, 텍스트 및 굵기 붙이기는 앞·뒤 쪽을 계속 거절한다. 공유 캡처에서 앞·뒤 쪽을 기억한 경우에만 다른 탭의 원본 용지 유지 붙이기 전용임을 안내한다.

Windows 고정 256패치 `2d33cc40da36477e`의 기존 `paper-probe.exe`를 디버거에서 실행했다. 사본 계획 조회·사본 생성 호출의 원본 쪽 인자만 0 및 2로 각각 바꿨다. 대상은 중간 쪽(1)으로 유지했다. 네 조합에서 원본 사본 생성, 대상 계획, 적용이 모두 성공했다. raw 계획은 `page=1`, `insertionParagraph=2`, `paperChanged=true`, `styleChanged=false`, `sectionsAdded=2`였다. 결과는 4쪽·3구역이며 같은 형식 재열기 결과의 용지 순서는 대상→원본→대상이었다. 프로브 두 실행의 종료 코드는 0이었다. 런타임 인자 변경 스크립트는 `build/g061-paper-copy/raw-source-edge-control.cs`다.

도메인 표적은 양형식에서 원본 첫·끝의 복사 텍스트와 용지를 재열어 대조한다. 한 번의 Undo는 사전 대상 바이트와 같고, Redo는 신규 저장 파일 바이트와 같다. 원본의 디스크에서 읽은 입력 바이트와 원본 모델 직렬화 바이트를 각각 비교한다. 교차 형식, 한 쪽 원본, 다른 호스트, 오래된 원본 및 기존 앞·뒤 쪽 삭제·텍스트·굵기 보호를 확인한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --test native_body_page_text_copy different_paper_body_page_
```

실행 로그는 `build/g061-paper-copy/source-edge-domain-final.log`다. 격리 HWND 하니스는 기존 앞·뒤 대상 시나리오에서 각각 앞·뒤 원본을 캡처하도록 변경했다. Windows 메타데이터 검사의 로그는 `source-edge-hwnd-check.log`다. 새 전체 GUI 링크나 실제 HWND 실행은 이번 범위에 포함하지 않았다.

최종 Windows 도메인 표적은 2개 통과(10.47초)이며 격리 HWND 소스 메타데이터 검사도 통과했다.
