# G105 HWP 겹침 표와 캡션의 Win32 저장

기준은 `fbd33d5a3342c93faef14d45bd8d5cd6a8c4b73c`다. [기존 캡션 원점 검증](nr-17-g105-g106-caption-offset-storage.md)의 양수·음수 HWP 시료를 재사용했다. 준비 엔진은 `51a97fdb577378f1`이다.

격리 Win32 창에서 첫 본문의 한 글자를 찾기·바꾸기로 수정하고 Shell 다른 이름 저장을 취소한 뒤 같은 경로를 다시 선택해 승인한다. 취소는 dirty 개정·연결·원본 파일 ID와 바이트를 유지한다. 승인된 사본을 별도 편집기로 열어 전체 쪽 투영, 후속 본문 일곱 줄의 Unicode·UTF-16 시작과 캐럿 Y, 두 번째 표의 Y, 캡션 소유자와 텍스트를 대조한다.

캡션 라인은 제품 본문 `PageTextRun` 투영에 포함되지 않는다. 캡션 원점은 기존 원시 렌더 검사와 그 검사에 연결된 저장 바이트 지문을 기준으로 확인한다. 보존된 캡션의 Y는 양수 시료 292.85 DIP, 음수 시료 283.75 DIP다. 편집기의 한 번의 Undo와 일반 저장으로 사본을 입력과 같은 바이트로 되돌리고, 원본의 파일 ID와 바이트를 다시 확인한다.

별도 합성 페이지 경계 겹침 시료의 손실 보고, 기존 대상, 미생성 출력, 원본은 제품 파일 포트 회귀에서 검사한다. 이 대조는 지원되는 같은 형식 HWP 저장과 형식 변환 거절의 경계를 확인한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$c = @('test','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/n018/target')
cargo @c --features native-isolated-desktop-tests --bin jueony-editor-native g105_ -- --nocapture
cargo @c --test native_overlap_caption_storage -- --nocapture
cargo @c --test native_multipage_storage page_crossing_overlap_with_metadata_loss -- --nocapture
```

`TEMP`와 `TMP`는 `build/g105/profiles`에 격리했다. 독립 한글, 설치본과 운영 문서는 사용하지 않았다.

Windows GNU 오프라인 표적 3건이 통과했다. Shell 검사 1건은 두 부호 모두 실제 승인·취소와 사본 재열기를 수행했고, 저장 사본 SHA-256은 이전의 캡션 원점 검증과 일치했다. 도메인의 같은 형식 저장 1건과 겹침 변환 거절 1건도 통과했다. 로그는 `ui-final.log`, `storage.log`, `protection.log`다. 첫 Shell 검사는 캡션을 본문 투영에서 직접 찾는 단언 때문에 실패했다. 원시 캡션 검증과 연결된 전체 저장 지문으로 대조하도록 수정했다. 제품 코드 변경은 없었다.
