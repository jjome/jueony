# A050 OpenAI 한 글자 교체 메뉴

기준 18b7adbd. 새 메뉴 ID 1649가 비어 있음을 확인했다. 기존 1615 병합 문구 제안은 유지한다. 새 제안은 정확한 대표 셀 문단에 유일하게 나타나는 한 Unicode 스칼라를 봉인한다. 편집 승인에서 같은 대표 셀, 문단과 범위, 편집기, 쪽, 디스크 소스와 버전을 기존 도구로 확인한다. 전송 승인 뒤에도 대상 seal과 실제 전송 문구를 다시 대조한다. 전송 문구는 고정 지시와 선택 글자 하나이며 문단 번호·주소·나머지 내용은 포함하지 않는다. 기존 N045 경계와 별도 편집 확인을 사용한다. 엄격 스키마는 slot 0 및 교체 글자 하나만 받는다. 추가 필드나 길이 위반을 로컬에서도 거절한다.

공식 255패치 엔진 14adbbf83c779371 및 Windows GNU Rust 1.93.1 기존 오프라인 캐시. build/rhwp-wrap/g098/build-a050-model-gated.ps1은 각 컴파일 전에 여유 2GiB 이상을 기다렸다. 폐기 프로필의 a050-model.exe에서 양형식 신규 모의 WinHTTP, 기존 1615, 전역 메뉴 ID 3건 통과(a050-model-final.log). 정책 누락, 추가 인자·두 글자, 편집 취소 및 승인 후 다른 셀 거절, 정상 사본과 단일 Undo를 검증했다. 기존 A050 탭 거절은 동일 승인 seal을 재사용한다. 모의 신규 경로에서는 탭 변경을 따로 주입하지 않았다.

일반 진입점은 테스트 플래그 없이 rustc --crate-type bin으로 링크했다(a050-model-ordinary.exe). Cargo 릴리스 검사는 하지 않았다. R10 shim은 새 타입 추가 없이 컴파일했고 전체 49건 통과(a050-model-r10-final.log). 하니스 직접 rustc에서 기존 rhwp_wrap extern을 명시했다. A023/A035/A036 모의 회귀 3건 통과(a050-model-neighbor.log). G086 첫 실행은 기존 루프백의 연결 리셋으로 실패했고 단독 재실행 통과(a050-model-g086-retry.log). 외부 계정/실제 WinHTTP 대상 서비스는 사용하지 않았다.

## f186ac57 사전 통합

f186ac57에 A050 후보 63174f50만 이식했다. 충돌한 window.rs의 두 분류식에서 A008 NextStyle과 A050 ReplacePrimaryChar를 모두 유지했다. 정적 ID 검사는 205개가 고유하며 A023 1647, A008 1648, A050 1649를 확인했다.

기존 공식 255패치 엔진 캐시와 격리 프로필에서 build/rhwp-wrap/g098/build-a050-f186.ps1로 빌드했다. a050-f186.exe native_openai_a050_single_character_menu document_menu::tests --include-ignored --test-threads=1 --nocapture 2건 통과(a050-f186-final.log). 동일 바이너리로 A008·A023·A035·A036·G086 5건 통과(a050-f186-neighbor.log). link-a050-f186-bin.ps1로 테스트 플래그 없이 일반 바이너리 링크 성공(a050-f186-bin.log). 각 링크 전 2GiB 이상을 확인했다. 승인 뒤 다른 탭의 직접 주입은 기존 nr-12-a050-second-paragraph-win32.md를 참조한다. 실제 외부 계정과 Cargo 전체 빌드는 미실행이다.
