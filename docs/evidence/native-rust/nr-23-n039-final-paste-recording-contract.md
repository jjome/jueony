# NR-23 N039 · 마지막 문단 두 줄 붙여넣기의 승인 계약

기준은 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`다. 마지막 본문 문단의 끝에서 두 줄을 붙이는 기존 편집을 대조했다. `domain/services/body_paste.rs`는 줄바꿈을 정규화하고 한 번의 이력으로 적용한다. 래퍼의 `rhwp/body_paste.rs`는 체크포인트 안에서 문단을 나누고 문단 수와 결과 원문을 대조한다. 스키마 1의 선택 치환은 여전히 단일 바이트 범위이며 내장 줄바꿈을 거절한다.

## 제안 계약과 보류 조건

- 대상은 마지막 구역의 마지막 일반 본문 문단과 정확한 끝 캐럿이다. 문단 원문, 방향, 문단 스타일·셰이프 및 기존 문자 서식을 승인과 재생에서 비교한다. 원문의 뒤에 문단이나 별도 내용이 생기면 다시 검토해야 한다.
- 입력은 개행 한 개로 나뉜 비어 있지 않은 일반 텍스트 두 줄이다. 승인에는 원래 문단과 적용 후 두 문단을 표시한다. 새 문단과 기존 문단의 텍스트·방향·서식이 검토 결과와 일치할 때만 새 명령을 게시한다.
- 검증은 이력 확정 전에 같은 체크포인트 안에서 이루어져야 한다. `publish_recorded_edit`는 기록 게시 실패에는 복원하지만, 편집 콜백의 오류는 즉시 반환한다. 따라서 구조 편집이 성공한 뒤 콜백에서 결과 검증 오류를 반환하는 단순 연결은 편집을 남길 수 있다. 독립적인 스냅샷 복구와 결과 검증 포트가 있어야 한다.

현행 구조 편집은 문단 수와 원문을 대조하지만 두 결과 문단의 방향과 전체 문자 서식을 원자적으로 비교하는 승인 포트는 없다. `paragraph_geometry`의 공개 값도 문단 여백과 간격을 담으며 방향과 서식 전체를 포함하지 않는다. 기존 Windows 시험은 평문 두 줄, 기존 글자 굵기, 재열기와 Undo까지 증명한다. 방향·전체 서식 보존 및 편집 후 검증 실패를 주입한 원복 증거가 없어 새 명령, 제품 코드와 스키마 변경을 보류했다.

## 격리 Windows 재현

공식 입력 `14adbbf83c779371`의 패치 255개를 대조하고 기존 Windows GNU 캐시로 래퍼 및 표적 하니스를 빌드한다. 아래 명령은 임시 프로필·합성 자료에서 실행한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-final-paste-contract'
& "$out/editor.exe" native_final_paragraph_two_line_paste_is_not_a_single_range_recording --include-ignored --test-threads=1
& "$out/editor.exe" native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats --include-ignored --test-threads=1
~~~

공식 캐시로 현재 래퍼와 Win32 표적을 빌드했고 위 시험 두 개가 통과했다. 로그는 `build/rhwp-wrap/nr23-n039-final-paste-contract/build.log`와 `run.log`다. 전체 Cargo 빌드는 실행하지 않았다.
