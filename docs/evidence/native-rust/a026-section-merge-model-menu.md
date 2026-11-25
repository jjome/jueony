# A026 인접 본문 구역 합치기 모델 승인

통합 기준 `cf4aea76f09296dc20b6980be190bb4d938795b5`, 원본 후보 `f866dd6fed75cd3abfdef2dc3935bc5b8d6260aa`, 통합 ref `codex/a026-model-cf4aea76`. 메뉴·모델 작업자·창 등록 충돌에서 A028 1666을 유지하고 A026 1667만 추가했다. 기존 1653–1665, A001/A002, OCR 1803, N016 경로를 기준과 대조했다.

현재 일반 본문 캐럿이 속한 구역을 직전 구역과 합친다. 탭, 버전, 물리 쪽, 캐럿과 파일 지문은 앱이 보관한다. 기존 구역 합치기 지문으로 인접 경계와 내용을 묶고, 같은 형식 임시 사본에서 지원과 저장·재열기를 확인한다. N045 전송 동의에는 고정 지시와 슬롯 0만 사용한다. 모델 요청에 원문과 구역 주소가 없다. 별도 편집 승인 후 원래 경계와 문서 상태를 한 번 더 확인한다. 표·다단·보호에 대한 기존 편집 포트의 거절 조건을 그대로 사용한다.

공식 준비 엔진 `2d33cc40da36477e`의 패치 256개 SHA-256을 매니페스트와 대조했다. 검증에는 기존 오프라인 캐시와 폐기용 Windows 프로필을 사용했다.

```powershell
$common = @('--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target')
cargo check @common --bin jueony-editor-native --test native_r10_context_boundary
foreach ($filter in @('native_openai_a026_section_merge','win32_menu_ids_match_only_genuine_menu_commands','hidden_win32_section_merge_keeps_the_page_break_and_neighbor_in_both_formats')) {
    cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests $filter -- --nocapture --test-threads=1
}
```

정규 바이너리 및 R10 타입 검사, 격리 Win32 루프백, 메뉴 고유성, 기존 수동 구역 합치기 표적이 통과했다. 양형식에서 첫 구역 거절, N045 취소 시 무전송, 편집 승인 취소, 응답의 구역 주소 주입 거절, 승인 뒤 캐럿 이동 거절을 확인했다. 적용 전 4쪽과 적용 후 3쪽의 같은 형식 사본을 각각 재열었다. 원본, 오른쪽 본문, 단일 Undo와 기존 수동 경로의 이웃 구역 및 쪽 나누기를 확인했다. 표·다단·보호에 대한 별도 새 Win32 입력과 실제 외부 호출은 실행하지 않았다.

통합 검증 로그와 격리 프로필은 작업트리의 `build/rhwp-wrap/a026-model-cf4aea76` 아래에 있다. A028·A001/A002·N016·OCR의 별도 실행 표적은 이번 범위에 포함하지 않았다.
