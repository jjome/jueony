# N013 기관 스타일마당 v1 읽기 전용 미리보기

기준 `76f906c3ef72c4302ea3a11b84510b71f4808b3c`. 현재 트리의 `style-gallery-profile.ts`, `style-gallery-portable.ts`, `style-gallery-controller.ts`와 보존 커밋 `3c35a1e8`의 `apps/editor/src/modules/document/domain/style-package.ts`를 대조했다.

- 기관 프로필의 ID·이름·기관명, 항목 ID·라벨, 패키지의 글자·문단 정의, 패키지 내 다음 스타일 인덱스, 번호키 선언을 검사한다. NFC 이름 중복과 잘못된 참조를 거절한다. 패키지 인덱스는 문서 스타일 ID로 사용하지 않는다.
- 로컬 절대 경로의 일반 JSON 파일을 쓰기·삭제 공유 없이 연다. 상위 디렉터리는 기존 고정 디렉터리 검사로 확인한다. UTF-8을 검증하고, Rust 기존 읽기 포트의 4 MiB 제한과 레거시의 UTF-16 코드 단위 200만 제한을 적용한다.
- 원본 SHA-256은 JSON 공백까지 포함한 정확한 파일 바이트를 식별한다. 개별 정의 SHA-256은 Rust가 검사한 이름·영문 이름·유형·다음 인덱스·기본 모양의 JSON 표현을 식별한다. 재포맷만 하면 파일 지문만 달라지고, 같은 이름·인덱스에서 글자 크기를 바꾸면 두 지문이 달라진다. 이 지문을 레거시 브라우저의 프로필 지문이나 현재 HWP·HWPX 정의의 호환성 증거로 해석하지 않는다.
- 요청한 업무 ID와 기존 앱 업무 저장소의 활성 업무를 읽기 전·후에 대조한다. 미리보기는 파일 내용을 출력하는 조회 명령이다. 번호키는 선언으로만 표시하며 문서, 프로필 파일, 번호키 파일을 쓰는 경로가 없다.

기본 글자·문단 모양의 v1 하위 범위를 지원한다. 탭·장식·문단 번호·개요·번호 글자 모양이 포함된 패키지는 명시적으로 거절한다. 문서의 기존 스타일과의 비교, 적용, 번호 배정, Win32 창 메뉴 및 실제 기관 파일은 이번 범위 밖이다.

## 재현

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked --test n013_style_gallery_preview
jueony-workspace preview-style-gallery <absolute-gallery.json> <absolute-workspaces-directory> <active-workspace-id>
```

표적 검사는 합성 JSON과 폐기용 업무 저장소를 생성한다. 정상 출력, 같은 이름·인덱스의 10pt→13pt 정의 변경, JSON 재포맷, 다른 창을 통한 업무 전환, UNC 거절, 손상 JSON, 중복 슬롯, 유효하지 않은 다음 스타일, 비지원 모양을 재현한다. 소스·업무 스냅샷과 기존 번호키 파일의 바이트를 비교한다.

이번 검수에서는 메모리 제약으로 전체 Cargo 빌드를 시작하지 않았다. Windows GNU Rust 1.93.1에서 검사 대상 작업공간 모듈과 실제 `jueony-workspace` CLI 소스를 직접 컴파일하는 경량 하니스를 사용했다. 이전 빌드의 캐시에서 의존 라이브러리를 재사용했고, 미리보기가 호출하지 않는 채팅 모델 설정·승인 접점은 하니스에서 대체했다. 두 표적 검사와 CLI 도움말이 통과했다. 정상·다른 업무의 CLI 종료 상태와 JSON 출력도 표적 검사에서 확인했다. 실행 스크립트와 로그는 각각 `build/n013-gallery-preview/run-targeted.ps1`, `build/n013-gallery-preview/targeted-final.log`에 있다. 255패치 엔진 통합 빌드와 위 Cargo 명령은 미실행이다.
