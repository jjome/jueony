# NR-23 N039 · G088의 편집 후 검증 실패 재현

기준은 `60d7b3b1501ed9813c17a8ad21fd960b8ef62575`다. 메모리 조회 값은 5,094,616 KiB였다. 공식 엔진 `14adbbf83c779371`의 255개 패치를 대조했고, 엔진 및 래퍼 소스가 일치하는 기존 Windows GNU 캐시로 라이브러리 표적만 링크했다.

합성 HWP·HWPX의 마지막 문단 `기존🙂` 끝에 UTF-8 바이트 주소로 `첫🚀`와 `둘째`를 붙인다. 실행 전 별도 한 글자 편집을 Undo해 Redo를 만든다. 구조 편집 성공 직후 검증 실패를 편집 콜백에서 주입하자 두 형식에서 모두 새 문단과 바뀐 원문이 활성 문서에 남았다. 문서 리비전은 그대로였고 기록 게시 콜백은 호출되지 않았다. 기존 Redo는 실행됐지만 그 사실로 검증 실패 즉시 원복을 보장할 수 없다. 원본은 메모리의 입력 바이트로 사용했으며 새 기록 파일은 게시하지 않았다.

G088의 기존 게시 실패 분기는 체크포인트 복원을 호출하지만, 편집 콜백의 오류는 그 분기에 도달하기 전에 반환된다. 이번 재현은 그 차이를 실제 엔진에서 확인한다. 방향과 승인 소유자를 함께 검증하는 두 문단 원자 적용 및 정상 재실행은 미확인이다. 스키마 1과 일반 붙여넣기를 유지하고 새 레시피는 보류했다.

## 재현

[임시 표적 소스](nr-23-n039-g088-paste-probe.rs)를 격리 체크아웃의 `apps/editor-native/src/domain/services/editing.rs` 끝에 붙인 뒤 기존 Windows GNU 캐시로 `lib.rs`의 테스트 바이너리만 빌드한다. 임시 소스는 빌드 직후 복구한다. 결과는 `build/rhwp-wrap/nr23-n039-rollback-gate/build.log` 및 `run.log`에 있다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-rollback-gate'
& "$out/lib-tests.exe" audit_g088_edit_callback_after_unicode_paste --nocapture --test-threads=1
~~~

표적의 PASS는 양형식에서 부분 편집 결함을 재현했다는 뜻이다. 제품 코드와 공용 진행표는 수정하지 않았다.
