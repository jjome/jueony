# G092 예약 글상자 정렬값의 교차 저장 보호

기준 `eb79cc63fb82dc91b634d3d7681990945a1d0cb4`. 이전 `03929663`에서 재현한 HWP LIST_HEADER `0x10060`은 HWPX로 내보내면 `0x0`, Top, `known=true`가 됐다.

래퍼의 공통 `EngineDocument::encode`에서 HWP 원본을 HWPX로 내보낼 때 글상자의 정렬 비트 5–6이 예약값 3이면 직렬화 전에 `ContentLoss`를 반환한다. 기존 필드 손실 검사의 본문·중첩 스토리 순회를 재사용한다. HWP→HWP 저장과 표현 가능한 위·가운데·아래 정렬에는 기존 인코딩 규약을 적용한다. GUI 사본 저장과 CLI `convert`는 공통 저장 경로에서 인코딩에 성공한 뒤에 파일을 생성한다.

| 검증 | 결과 |
| --- | --- |
| 래퍼 전체 | 94건 통과. 예약값 HWP→HWPX는 `ContentLoss`. 동일 HWP 사본 재열기에서 `0x10060` 보존. 표현 가능한 위·가운데·아래는 HWP→HWPX→HWP 왕복에서 알려진 정렬 유지. 기존 HWPX 전용 필드의 HWP 변환 거절도 통과. |
| 격리 Win32 | 3건 통과. 글상자 예약값으로 Win32 편집기의 사본 저장 포트를 호출하면 `ContentLoss`와 대상 없음, 원본 경로와 바이트 보존, 동일 HWP 사본의 바이트 동일을 확인했다. 별도 기존 시험에서 실제 파일 손실 안내 HWND와 글상자 `P` 회귀도 통과했다. |
| CLI 실제 바이너리 | 합성 예약값의 `convert`가 종료 코드 1과 `Document(ContentLoss)`를 반환했고 HWPX 대상이 생성되지 않았다. HWP 동일 형식 사본은 원본과 SHA-256이 같았다. 알려진 정렬의 HWP→HWPX 및 HWPX→HWP 변환은 종료 코드 0이었다. |

```powershell
$o = 'build/rhwp-wrap/nr15-g092-loss'
& "$o/wrapper-tests.exe" --test-threads=2
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture reserved_textbox_alignment_save_as_refuses_loss loss_notice_explains_the_rejection native_selected_textbox_modal
$source = (Resolve-Path 'apps/editor-native/tests/fixtures/textbox-reserved-alignment.hwp').Path
$target = Join-Path (Resolve-Path $o).Path "$([guid]::NewGuid()).hwpx"
& "$o/jueony-doc.exe" convert $source $target
# 기대 결과는 종료 코드 1, ContentLoss, $target 없음이다.
git diff --check
```

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 사용했다. GUI 파일 선택기에서 확장자를 입력하는 전체 흐름과 중첩 위치별 전수 검증, 설치 릴리스 검증은 실행하지 않았다.

| 로그 | SHA-256 |
| --- | --- |
| `build/rhwp-wrap/nr15-g092-loss/wrapper-full.log` | `1e985161f6e9fa85011931c718b9c617d8d9abe9841b849b4a176c60cf4918a2` |
| `build/rhwp-wrap/nr15-g092-loss/win32.log` | `3c3c07a9b1e0427340bf53cd57367438ec64ff7fba7028543039608bfc34aaaa` |
| `build/rhwp-wrap/nr15-g092-loss/cli.log` | `14278b6e5d9641e2f099046ab2b687248d2d30b6494789a48e8d0ab224665fe7` |
