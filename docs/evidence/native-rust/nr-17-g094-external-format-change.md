# NR-17 G094 외부 형식 변경과 명시적 재연결

기준 `a8ac6885807366231fa8065bd9445a5f6fbe0f8c`. 준비 엔진 `51a97fdb577378f1`의 Windows GNU 캐시를 사용했다. `a9741aba`와 기준 사이의 편집기·래퍼 소스 및 엔진 패치가 동일함을 확인하고 해당 Windows 라이브러리로 파일 포트 시험을 빌드했다.

합성 문서를 HWP 및 HWPX로 연결한 뒤 한글과 보조 평면 문자를 편집했다. 같은 파일 경로에서 파일을 잘라 반대 형식 바이트를 썼다. 이름 바꾸기나 새 파일 교체 없이 처리한 동일 파일 제어 시험이다.

- HWP→HWPX와 HWPX→HWP 모두 일반 저장은 `ExternalChange`, 기존 확장자로 다시 열기는 `FormatMismatch`였다. 이미 존재하는 Save As 대상은 `TargetExists`였다. 거절 뒤에도 미저장 본문 및 Undo/Redo가 유지됐고 일반 저장은 계속 거절됐다.
- 새 경로와 맞는 확장자로 Save As를 실행하면 사본으로 재연결됐다. 뒤의 일반 저장은 그 사본을 업데이트했고 재열기 본문도 일치했다. 충돌이 난 원래 경로의 외부 바이트와 기존 대상은 유지됐다. 외부 바이트 자체는 올바른 확장자의 별도 경로에서 명시적으로 열 수 있었다.
- Ctrl+S는 코드상 기존 `FileCommand::Save`와 파일 세션을 통해 같은 저장 포트를 호출한다. `ExternalChange`의 Win32 문구는 “다른 프로그램에서 파일을 변경했습니다. 새 이름으로 저장하세요.”다. 이 회차는 Windows 파일 포트 실행이며 실제 키 주입·HWND 오류창·별도 변경 프로세스·파일 ID API 실측은 미실행이다.

초기 시험은 올바른 확장자로 다시 연 HWPX 외부본을 명시적으로 재저장한 뒤 ZIP 바이트까지 같아야 한다고 단언했다. 이는 실패했다. 최종 시험은 외부본을 열기만 하고, 재저장은 새로 연결한 사본에서 검사한다.

```powershell
& 'build/rhwp-wrap/nr17-g094-a8/native-file.exe' --nocapture --test-threads=1
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_file_flow -- --nocapture --test-threads=1
git diff --check
```

Windows 파일 포트 5건 통과. `build/rhwp-wrap/nr17-g094-a8/native-file-final.log` SHA-256은 `17beebf0c99bf21f24757051ab94d89337dfd1c04db249e6bf1b8a60155b31be`다.
