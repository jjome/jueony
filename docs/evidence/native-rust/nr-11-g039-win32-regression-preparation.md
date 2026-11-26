# NR-11 G039 1852 격리 Win32 회귀 준비

기준 `255f7b0f30b36da4188ec7c8410952ea7a10b182`. 시험 케이스는 HWND의 실제 1852 메시지, 소유 스타일/정렬 팝업, 소유 승인 창의 변경 전후, 취소, 승인 직전의 교차 탭·리비전 변경 거절, 한 번 Undo/Redo와 동형식 사본 재열기를 검사하도록 준비했다. 교차 탭은 기존 N020의 시험 훅으로 재현한다. 실제 키보드·마우스나 운영 프로필을 사용하지 않는다. 각 형식은 별도 프로세스에서 실행한다.

1. 격리된 새 빈 폴더를 만들고 프로세스 환경의 `JUEONY_G039_SYNTHETIC_FIXTURES`에 그 폴더를 지정한다.
2. 격리 257 준비 엔진과 기존 의존 캐시로 래퍼 시험 실행기를 만든 뒤 `rhwp::paragraph_alignment::tests::g039_export_native_style_alignment_fixtures --exact --ignored --nocapture --test-threads=1`을 실행한다. 기존 저장 줄 양성 표적과 동일한 시료의 `source.hwp`와 `source.hwpx`를 새 파일로 내보낸다.
3. 257 준비 경로를 사용하는 정확한 앱 시험 실행기에 `native-isolated-desktop-tests`를 포함한다. `window::window_body_style::g039_win32::g039_native_style_alignment_hwp --exact --ignored --nocapture --test-threads=1`과 `window::window_body_style::g039_win32::g039_native_style_alignment_hwpx --exact --ignored --nocapture --test-threads=1`을 각각 독립 프로세스로 실행한다.

257 준비 복사본은 작업트리의 `build/g039-257/validation/build/rhwp-wrap/pinned-rhwp`다. 고정 upstream은 `1a76570e833917d15817415a53c09ad61ab3203f`이며 표준 목록 및 빌드 스크립트로 계산한 source ID는 `ccf528d99a449241`이다. 기존 매니페스트와 앞 256항의 이름·SHA-256 일치 및 257 패치 역적용 검사를 거쳐 격리 복사본에만 표준 스키마의 매니페스트를 기록했다.

| 공급물 | SHA-256 |
| --- | --- |
| `.jueony-prepared.json` | `45f938c5ad50231372df78306a4aaa6b950f06c0e93fe9aebe2f7303ad4f92ff` |
| `src/document_core/commands/style_references.rs` | `bbf19ef9601aa1ab8c12c723a49f5a5a09784a5f89a378b44eedf51607b290f6` |
| 의존 캐시의 `librhwp.rlib` | `103d25b3a88e5ac49630da3b178c0b4e043af395474657c6ea36da8f3ddd0c5d` |
| 의존 캐시의 `rhwp.dll` | `78b35596910a6f6de5dc177ada31ba1f9256074d1f1100785e97ddc030068ca4` |

위 출력은 `build/g039-257/target/x86_64-pc-windows-gnu/debug/deps`에서 이전 양형식 표적이 실제 사용한 빌드의 지문이다. 이를 회귀 실행 파일의 지문으로 사용하지 않는다. 래퍼 재현용 Cargo 홈은 `build/g039-257/cargo`, 타깃은 `build/g039-257/target`이며 `--locked --offline --jobs 1 --target x86_64-pc-windows-gnu`를 사용한다. 경로가 달라지는 #17 환경에서는 이전 `rlib`를 직접 링크하기 전에 Cargo가 일치 여부를 판정하게 한다.

이 커밋은 Win32 회귀 시험 소스 준비다. 새 GUI 링크와 실행은 하지 않았다. 래퍼 추가 시료 내보내기 재실행은 다른 컴파일러 2개 및 가용 메모리 1,331,312 KiB가 확인되어 보류했다. 기존 두 성공·두 거절 시험의 실행 기준은 `255f7b0f30b36da4188ec7c8410952ea7a10b182`다.
