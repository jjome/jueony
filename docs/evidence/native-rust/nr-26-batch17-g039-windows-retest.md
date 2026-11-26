# NR-26 17차 Windows G039 재검수

제품 기준은 15차 312e82386ed15f15a110cfc22d5f41c5912fde3f다. 지정 d96b5c783b7d029a29ac6662fc9788afec930218만 적용한 후보 41abdb5242d384b46b48075e24ecc07305821f9a, 트리 6d360547eae04efad35f0810256c8587130078b2에서 실행했다. 두 기준 간 변경은 G039 Win32 시험 드라이버 한 파일과 그 근거 문서다. 엔진·Prepare 스크립트·Cargo manifest/lock과 제품 경로 코드가 동일하다. 엔진 ccf528d99a449241, 257패치 공식 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 다시 대조했다.

전용 검수 경로 build/nr26/batch17이다. 정확 후보 git archive와 시험 파일 원본·후보를 별도 보관했다. 15차 스냅샷의 시험 파일을 백업한 뒤 해당 파일만 잠시 교체해 같은 소스 절대 경로와 오프라인 Cargo 캐시·프로필을 재사용했다. 17차 EXE는 별도 경로에 복사한 뒤 원래 15차 시험 파일과 EXE를 복원했다. 15차 아카이브·원시 실행 결과·Cargo 명령·EXE·엔진 매니페스트·시험 소스·합성 시료 두 개의 전후 지문을 대조했고 여덟 항목이 모두 같았다. Cargo 빌드 영수증에서 rhwp, rhwp_wrap, 앱 라이브러리는 fresh였고 격리 앱 시험 바이너리를 새로 생성했다.

Windows GNU release cargo check --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native의 일반 및 --tests --features native-isolated-desktop-tests,model-loopback-tests 구성은 모두 종료 코드 0이다. 이어서 같은 15차 Cargo profile로 cargo test --no-run을 실행했다. 엔진·래퍼·앱 opt-level 0, debug 0, LTO 비활성, 링크 스레드 1, 프로세스 저우선순위다. 링크 시작 가용 물리 4,682,289,152바이트, 커밋 32,685,166,592바이트, 경합 컴파일러 0개. 테스트 바이너리와 목록 생성 모두 종료 코드 0이다.

목록 829개에서 아래 네 이름을 모듈 경로까지 확정해 별도 폐기 프로세스에서 각각 --exact --include-ignored --test-threads=1로 실행했다. 통과 4, 실패·미등록·시간 초과 0이다. 나머지 825개는 미실행이다.

| 표적 | 실제 결과 |
| --- | --- |
| g039_native_style_alignment_hwp | 통과, 종료 0 |
| g039_native_style_alignment_hwpx | 통과, 종료 0 |
| native_rectangle_size_macro_records_and_replays_both_formats | 통과, 종료 0 |
| native_openai_n005_hwp_2x2 | 통과, 종료 0 |

15차 드라이버는 첫 팝업 끝의 공유 스타일을 선택했다. 새 드라이버는 열어 확인한 실제 선언에서 목표 스타일 순서를 계산하고 가운데 정렬 니모닉을 사용한다. 두 형식에서 실제 1852 소유 메뉴·승인창의 전후 값, 취소·교차 탭·오래된 리비전 거절, 승인, Undo/Redo, 동형식 재열기를 통과했다. JUEONY_G039_SYNTHETIC_FIXTURES의 합성 HWP/HWPX는 15차의 검증 시료를 별도 복사해 사용했고 실행 전후 SHA가 일치했다.

| 산출물 | SHA-256 |
| --- | --- |
| product.tar | a9dc745a0b3db4518f43257760e92b9636973fcc21348fac89ed4945e9d7ac0f |
| batch15-original-test.rs | 38ba16dc55bdcf020985471754a46a6b3d706d827184b92df24291f25fd87385 |
| batch17-test.rs | 46ba4cf58cfda0a50b8e8c92c07e6e6021a47e9c312443cfc3cb199f05ecec4d |
| isolated-app-tests.exe | b9c58ea4ba9b4a1742be7bc91268d2f5243ff2d98e0d0db3e64e1df80db73f15 |
| type-regular.log | d33aae20b1cdba69e2501c67cee5248c92e25cb47ec19d3b40ba1e635ac7aa9e |
| type-isolated.log | c1b7209a6f171f4641e923e03d31c3f18cb5c292062ba0f2e4df8d1802b64153 |
| cargo-test.jsonl | f7e9a3f4e1c3c4de4d42e885044d5559d7bc1ea15eddd0d228580f2872dab1b3 |
| test-list.log | 41a4843fad53e8122400fe5df81ca82490fd974206d669387fcb98ad9ed5d592 |
| hwnd-driver.log | b6a421673a91a133eaca7b8bba1186daf20a7fd36174dfe738f8c9aaebc623ba |
| batch15-preserved-before.json 및 batch15-preserved-after.json | 6ce822e11343bdae095959b6a45c55e244022d5c786164fab041eda61cbdc9e0 |

정규 설치, 한글 2024, 물리 입력·출력, 운영 프로필·계정 및 외부 요청은 미실행이다.

## 로컬 main 준비본

`549a31f8b`에 합친 뒤 프로젝트에서 `Build-RhwpWrap.ps1 -Action Prepare -Offline -Jobs 1`을 실행했다. 고정 upstream `1a76570e833917d15817415a53c09ad61ab3203f`의 257패치 준비본은 `ccf528d99a449241`이다. 프로젝트 준비 매니페스트 SHA-256은 `d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293`이며, 이전 256패치 준비본은 `build/rhwp-wrap/previous-rhwp-934fb4ec682f487bacbad0cc803a50c7`에 보존했다.

로컬 Cargo 인덱스에 `gix-pack`과 `walkdir 2.5.1`이 없어 첫 Windows 오프라인 의존 해석이 실패했다. 검증 브랜치의 로컬 캐시에서 `Cargo.lock` SHA-256과 일치하는 누락 아카이브 68개와 인덱스 54개를 복사했다. 이전 `walkdir` 인덱스의 버전 목록이 모두 남아 있음을 확인하고 이전 파일은 `build/rhwp-wrap/offline-index-backup-c756390f51704e64a802fdb881a63657`에 보존했다. Windows GNU 잠금 의존 그래프와 독립 준비본 대조가 종료 0이며 패치 257개와 소스 파일 2,117개가 일치했다.
