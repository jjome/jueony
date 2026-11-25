# NR-12 A007 표 쪽 나눔 Win32 모델 승인

통합 기준 `7580794546209188c56571ab575ca3e58c306c91`, 원본 후보 `53e40502d2068024f82e0cad63328eb618753d24`, 통합 ref `codex/a007-model-75807945`. `window.rs` 두 분기에서 A002 본문 문단 삽입과 A007 표 쪽 나눔을 모두 유지했다. A001 1663의 전송·새 탭과 A002 1664의 전송·본문 삽입 흐름을 기준과 대조했다. 메뉴 차이는 1665 등록 세 줄이며 1660, 1661, 1663, 1664, OCR 1803을 보존했다.

앱의 쪽 나눔 선택창에서 나누지 않음·셀 단위·행 단위 중 모드를 정한다. 제목행 수와 반복 설정은 해당 창에서 읽기 전용이다. 선택 모드·탭·표 주소·쪽·캐럿·리비전 및 내용 지문은 A007 내부 승인에 묶인다. N045 전송 동의에는 고정 지시와 슬롯 0만 제시한다. 전달되는 도구 스키마에는 선택 모드, 원본 경로, 셀 좌표와 문서 본문이 없다. 모델 응답 후 별도의 편집 승인과 대상 재검사를 거쳐 로컬 모드를 적용한다.

공식 준비 엔진 `2d33cc40da36477e`의 256개 패치와 SHA-256을 대조했다. 기존 오프라인 캐시와 폐기용 프로필을 사용했으며 신규 링크는 가용 메모리 2 GiB 조건을 확인한 뒤 시작했다.

```powershell
$common = @('--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target')
cargo check @common --bin jueony-editor-native --test native_r10_context_boundary
foreach ($filter in @('native_openai_a007_table_page_break','win32_menu_ids_match_only_genuine_menu_commands','preview::table_pagination::tests')) {
    cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests $filter -- --nocapture --test-threads=1
}
```

정규 바이너리·R10 타입 검사와 메뉴 ID 매핑이 통과했다. 합성 HWP/HWPX Win32 로컬 WinHTTP에서 모드 선택 취소, N045 취소로 인한 무전송, 모델의 모드·행 주입 거절, 편집 승인 취소, 승인 후 셀 이동에 따른 적용 거절을 확인했다. 두 형식에서 행 → 나누지 않음과 행 → 셀을 별도 편집 승인으로 적용했고, 같은 형식 사본과 Undo 후 사본을 재열어 모드, 제목행과 반복 플래그, 표 내용, 원본과 한 번의 Undo를 확인했다.

통합 표적은 Win32 루프백 1건, 메뉴 고유성·매핑 1건, 내부 승인 2건이 모두 통과했다. 내부 표적은 행 → 나누지 않음 → 셀 → 행의 세 전환을 확인했다. 이전 후보에서 기존 수동 대화상자 양형식 회귀도 통과했다. 통합 검증 로그와 격리 프로필은 작업트리의 `build/rhwp-wrap/a007-model-75807945`에 있다. 이번에는 A001·A002 실행 표적, 실제 외부 공급자와 독립 한글 앱을 실행하지 않았다.
