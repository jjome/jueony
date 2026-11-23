# NR-23 구역 용지 설정 기록 및 재생

G088의 첫 구역 명령은 기존 문서 포트인 `Jueony::set_section_page_setup`을 사용한다. 검토는 구역 번호와 변경 전후 용지 설정을 제공한다. 승인 토큰은 한 번 소비되며 편집기, 문서, 리비전에 묶인다. 문서 포트 적용이 성공하여 리비전이 변경되면 기록에 추가한다. 업무 양식 사본에서 재생할 때는 기록한 이전 구역 설정과 현재 설정을 비교하고, 불일치하면 사본의 실행을 중단한다.

## 저장 스키마

기존 본문 기록을 읽는다. 구역 명령을 처음 저장할 때 기록 스냅샷만 schema 2로 원자 교체한다. 기존 치환 정의 파일은 schema 1을 유지한다. schema 1에 구역 명령이 들어간 파일은 손상으로 처리하고 원래 바이트를 보존한다. 구역 명령을 지원하기 전 바이너리는 schema 2를 미지원 버전으로 처리한다.

## 검사

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr23/target --target x86_64-pc-windows-gnu --lib nr23_
```

- `nr23_section_setup_approval_and_form_replay_in_both_formats`는 HWP와 HWPX의 검토 취소, 같은 리비전에 대한 승인 두 건의 경합, 오래된 리비전 및 다른 편집기 승인 거절, 오류 시 기록 보존, 기록 및 사본 재생의 단일 Undo·Redo, 검토 결과 저장과 재열기, 원본 보존을 검사한다.
- `nr23_section_recording_upgrades_only_the_recording_schema`는 schema 1을 읽은 뒤 schema 2를 저장·재열기·재생하고, 치환 정의 파일과 손상 스냅샷은 원본 바이트가 남는지 검사한다.

## 통합 지점

공용 모델 변경은 용지 설정 타입 네 개의 Windows 직렬화 선언이다. 공용 Window와 메뉴는 01번이 검토 값 표시, 승인 전달, Undo 명령 연결을 통합한다. 다른 기록 작업이 schema 2를 추가한다면 기록 스냅샷 버전과 명령 태그를 함께 조정해야 한다.

## 실행 결과

기존 Windows GNU 의존성 캐시로 현재 라이브러리 테스트를 다시 빌드했다. `build/rhwp-wrap/nr23/section-tests.exe nr23_`는 4개 통과했다. `macro_`는 12개 통과했고 Windows junction 생성 권한이 필요한 기존 검사 1개는 건너뛰었다. 실행 로그는 `build/rhwp-wrap/nr23/section-tests.log`에 있다.
