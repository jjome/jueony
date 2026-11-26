# NR-24 B128 · Win32 암호 사본 저장

파일 메뉴 ID 1851을 등록했다. 작업 기준 35f236826의 등록표와 비교 시점 로컬 main 45573bd729e293d17b2ffa6c6fde29b3cbf4f145에 같은 ID가 없었다. 1849와 1850은 다른 작업에 남겼다.

현재 연결된 HWPX에서 마스킹된 두 암호 입력을 요청한다. 기존 소유 모달·UTF-16 읽기·컨트롤 Undo 지우기를 사용하고 UTF-8 변환 버퍼도 Zeroizing으로 보호한다. 불일치와 빈 값은 위치 선택 전 거절된다. 두 모달 전후 탭과 전환 세대, 문서 인스턴스와 개정, 검증된 원본 경로·파일 지문, TSF 준비 상태와 조합 세대를 대조한다. 위치 선택은 HWPX 전용이고 업무 저장 정책과 기존 no-clobber/readback을 거친다. 성공 시 별도 사본 안내만 갱신한다.

Windows GNU 1.93.1로 기존 읽기 전용 rhwp, gix, Windows 의존성 캐시를 연결해 래퍼, Git 이력 라이브러리, 편집기 라이브러리, Win32 시험 구성 및 native_file_flow를 rustc --emit metadata로 검사했다. 종료 0. 무시 경로 build/b128-menu/type.ps1과 type.log에 재현 명령과 로그를 보관했다. 로그 SHA-256 08ef519534939e431900fcc171ef913756ae9649abce24f2650e7dc0260447b7.

격리 HWND 시험 후보 native_password_copy_menu_preserves_source_and_dirty_revision에 확인 불일치 및 모달 취소, Shell 취소, 원본 경로·선점 대상 거절, 승인 사본 재열기, 원본·활성 탭·dirty 보존 및 Undo 뒤 캡처 거절, 동일 바이트의 다른 파일 ID 거절을 추가했다. 기존 파일 포트의 소형 게시 시험 19건과 새 메타데이터 검사는 별도 증거다. HWND 시험 실행과 native_file_flow 런타임 검증, 정규 설치 및 R05 평문 복구 수명은 미실행이다. 새 GUI 실행 파일 링크는 하지 않았다.

## 공개 파일 흐름 실행 준비

후보 d546e61e8b350263da3c5752d8987e0fd83e6322의 정확한 소스로 Windows GNU 1.93.1에서 래퍼, Git 이력, 편집기 라이브러리의 rlib를 격리 경로에 생성했다. 앞서 타입 검사를 통과한 읽기 전용 의존성 조합을 재사용해 이전 Git 이력 메타데이터 오류는 재현되지 않았다. 시작 가용 메모리는 2,263,552,000바이트였다. 실행 파일 링크 직전 가용 메모리가 1,575,047,168바이트로 내려가 2 GiB 조건에서 스크립트를 종료했다(23). 링크나 native_file_flow 실행은 시작하지 않았다.

재현 스크립트 build/b128-file-flow/repro.ps1, 빌드 로그 build/b128-file-flow/build.log, 로그 SHA-256 860d1f55f55b8b164bc970c195c8cc0b24ca5f00aed681147c247d0a22d67d93. 생성된 rlib를 그대로 재사용할 수 있으며 다음 실행에는 경쟁 링크가 없는 가용 메모리 2 GiB 이상이 필요하다. 실행 필터는 password_copy_preserves_bound_source_and_undo --exact --nocapture --test-threads=1이다. 앞선 소형 저장소 19건이 현재 실행 근거다.

## 공개 파일 흐름 실행 완료

정확한 후보 d546e61e8b350263da3c5752d8987e0fd83e6322의 기존 rlib 세 개를 그대로 재사용했다. 경쟁 링커 없이 링크 직전 가용 물리 메모리 4,909,047,808바이트, 커밋 여유 31,926,751,232바이트를 확인했다. Windows GNU 1.93.1로 native_file_flow 실행기를 단일 링커 스레드에서 한 번 링크했다. 재개 스크립트의 쓰이지 않는 param 행이 경고를 출력해 실행 후 재현 스크립트에서 제거했다.

password_copy_preserves_bound_source_and_undo --exact --nocapture --test-threads=1은 1건 통과, 0건 실패, 5건 필터링, 0.66초였다. 암호 확인 거절, 별도 사본의 암호 재열기와 일반 열기 거절, 기존 대상 보호, 원본 외부 변경 거절, 원본 바인딩과 Undo 후 같은 경로 저장을 실제 확인했다. 정규 HWND 메뉴·암호 모달은 이 표적에서 실행하지 않았다.

재현 build/b128-file-flow/resume.ps1. 실행기 SHA-256 1660f1b1a1b9b02836815bf4ad0d1f14b106475289054461cb1f5682dc09d84b. 실행 로그 build/b128-file-flow/run.log SHA-256 d91b00305a1597de7b6e50445a1496cb468bd59ecb9be0c19b83f29d2cb2d86c.
