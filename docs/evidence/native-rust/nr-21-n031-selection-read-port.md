# N031 현재 본문 선택 읽기 포트

기준 7e4d7172b84880241aa77e557a9b15931da4fb21. 창은 활성 본문의 UTF-8 선택과 문서 버전으로 검토를 생성하고, 기존 로컬 확인 창에만 공개용 텍스트를 전달할 수 있다. 취소 응답은 읽기 권한을 생성하지 않는다. 확인 응답은 한 번 소비되며 편집기 인스턴스, 활성 문서 ID·리비전과 선택 전체가 일치해야 승인 문자열을 반환한다. 포트 자체에는 전송·쓰기·시스템 조회 기능이 없다. 기본 취소 버튼은 기존 Win32 검수의 적용 대상이며, 이 변경에는 배포 메뉴와 대화상자 호출 배선이 포함되지 않는다.

고정 준비 엔진과 기존 Windows GNU Rust 1.93.1, LLVM-MinGW, 오프라인 Cargo 캐시 및 격리 TEMP/TMP를 사용했다.

```powershell
cargo test --lib --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target -- --exact selection_read::tests::local_selection_approval_binds_both_native_formats --nocapture
```

시험은 합성 HWP/HWPX에서 취소, 정확한 이모지 선택, 다른 문서·편집기, 더 넓게 바뀐 선택, 오래된 리비전, 원본 바이트와 Undo 보존을 대조한다.

Windows 오프라인 표적 종료 0. 1건 통과, 0건 실패, 155건 필터 제외. 로그 build/g124/n031-selection-port.log, SHA-256 0EC9B6F41E7F9E7306F1AA526BF1CE6B016DEEE7523EFB450C4B8E5FADABB375.
