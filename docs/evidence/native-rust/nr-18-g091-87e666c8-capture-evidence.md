# G091 후속 쪽 캡처 증거

기준 `87e666c8e7d408fb15c926f63af4493b3aa39da8`, 준비 엔진 `14adbbf83c779371`의 255개 패치. 독립 테스트 전용 Preview 포트는 미저장 활성 리비전, 현재 직접 Rectangle 하나, 정확한 모달 소유자와 UTF-8 범위를 요구한다. 해당 리비전에서 만든 스냅샷을 다시 열고 대상 쪽만 조판한다. 같은 주소와 텍스트 및 같은 쪽의 본문 캐럿을 확인한 경우에만 스냅샷과 증거를 반환한다. 기본 v3 기록과 v4 판독 경로에는 연결하지 않았다.

합성 HWP·HWPX를 격리 Win32 창에서 열고 첫 쪽의 같은 텍스트 글상자를 선택한 뒤 세 번째 쪽 글상자로 전환한다. 첫 쪽 캡처를 넘기면 거절하고 현재 캐럿과 소유자에서는 증거가 생성돼야 한다. 페이지 나누기만 달리한 같은 주소·텍스트의 스냅샷은 기록하려는 쪽에서 거절돼야 한다.

```powershell
& $testExe --exact window::window_tabs_test::window_table_caption_test::draft_text_box_rejects_repaginated_third_page_with_same_owner --nocapture --test-threads=1
```

255개 패치 해시를 확인하고 기존 엔진·의존성 아카이브를 재사용해 GNU Rust 1.93.1로 Win32 표적 하니스만 직접 빌드했다. SHA-256 `51b2dca6968ee7775d8c9e73429175e4122dfa4dab01d1ab5579a35e151e29c6`의 하니스에서 HWP·HWPX 표적 1건이 12.61초에 통과했다.
