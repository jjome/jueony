# NR-23 N040 · 시험용 합성 양식 로컬 등록

기준 리비전은 `e49c0afd`다. 합성 fixture 한 종 `SYN-N040-001`의 v1을 기존 업무별 반복 치환 정의와 양식 사본 기능으로 검수한다. 실행마다 임시 문서와 임시 프로필을 생성한다. 제품 코드, 내장 기본 초안, 정책 정의 및 저장 스키마는 그대로다.

## 로컬 절차

1. 격리 업무에서 사용자 제공 양식 파일을 열고 저장된 원본인지 확인한다. 이 시험의 원본은 제목과 본문에 시험용 합성을 표시한 한 문단짜리 HWP 또는 HWPX다.
2. 해당 업무에 `SYN-N040-001 / v1 / 시험용 합성 양식`이라는 반복 치환 정의를 등록한다. 찾을 문구는 식별자·버전·시험용 표기와 자리표시자를 모두 포함한 문단이다. 바꿀 문구는 같은 표기를 유지하고 필수 텍스트 변수 `${term}`을 넣는다.
3. 반복 치환 목록에서 사본 만들기를 선택한다. `term=검토 완료`를 입력하고 변경 내용을 검토한다. 승인한 뒤 원본 및 기존 대상과 다른 새 파일 이름을 선택한다. 저장된 파일은 새 탭에서 열린다.
4. 결과의 본문에서 식별자·버전·시험용 표기와 입력값을 확인한다. 시험은 승인 취소, 파일 대화상자 취소, 필수값 누락, 다른 버전의 원본, 원본·기존 대상 재선택, 다른 업무의 정의 미노출을 함께 다룬다.

이 절차의 식별자와 버전은 업무별 정의의 이름과 본문에 기록하는 사용자 규칙이다. 문구 검사는 대상 판본을 좁히지만 서명·인증이나 출처 확인을 제공하지 않는다. 승인 모달은 편집 사본 생성에 대한 사용자 확인이다. 기관의 인증 서식, 서식 등록부 및 배포, 전자결재, 공식 보존소, 한컴 한글 검증은 이 검수 범위 밖이다.

## Windows 재현

확인한 준비 엔진은 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 매니페스트 식별자는 `51a97fdb577378f1`이다. 254개 패치 이름과 SHA-256이 체크아웃과 일치한다. 기존 준비 엔진 사본을 worktree의 `build/rhwp-wrap/pinned-rhwp`에 두고 Windows GNU 도구로 아래 표적을 실행한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n040'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir "$out/target" --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests --no-run
$exe = Get-ChildItem "$out/target/x86_64-pc-windows-gnu/debug/deps" -Filter 'jueony_editor_native-*.exe' |
  Select-Object -First 1
& $exe.FullName native_business_form_menu_saves_only_approved_new_paths --include-ignored --test-threads=1
& $exe.FullName native_basic_drafts_review_save_and_reopen_hwpx --include-ignored --test-threads=1
~~~

Win32 메뉴, 입력·승인 모달, 새 탭과 HWPX 자식 프로세스 재열기를 사용한다. 경로 선택 및 취소는 파일 대화상자 테스트 포트로 주입한다. 두 형식 모두 저장한 결과를 다시 읽고 원본 SHA-256을 대조한다.

## 실행 결과

Rust 1.93.1 Windows GNU와 LLVM-MinGW를 사용했다. 검증된 기존 GNU 릴리스 의존성 캐시를 읽어 이 worktree의 래퍼, 편집기 라이브러리 및 테스트 바이너리를 `rustc`로 다시 빌드했다. 별도 출력에 생성한 `editor.exe`에서 위 두 필터가 통과했다. 사본 회귀는 HWP·HWPX를 순회했고 HWPX 자식 프로세스 1회가 통과했다. 기본 초안 회귀에서는 HWPX 자식 프로세스 3회가 통과했다. 실행 로그는 `build/rhwp-wrap/nr23-n040/build-cached.log`와 `build/rhwp-wrap/nr23-n040/win32.log`다.
