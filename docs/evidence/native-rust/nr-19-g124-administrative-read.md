# NR-19 G124 행정 양식 글꼴과 표 읽기 검수

기준은 `772b110387a5c769f6a4b2cc5b5c821d76ad6f66`이다. 독립 검사기가 기존 `jueony-doc inspect`, `audit` JSON을 편집기의 공개 읽기 전용 글꼴·배치·셀 조회와 대조한다. 공개 CLI나 제품 엔진은 변경하지 않았다.

## 재현

준비된 Windows GNU Rust 1.93.1과 LLVM-MinGW, 잠금 오프라인 Cargo 캐시, 패치 해시를 검증한 준비 엔진을 사용한다. 아래 명령의 부모 프로필과 임시 경로는 합성 위치로 지정하고, 독립 검사기는 각 CLI 자식에 격리 작업 경로와 프로필을 넘긴다. 출력은 기존에 존재하지 않는 디렉터리를 지정한다.

```powershell
cargo build --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-doc --example verify_administrative_audit
$bin = 'build/g124/target/x86_64-pc-windows-gnu/debug'
& "$bin/examples/verify_administrative_audit.exe" "$bin/jueony-doc.exe" build/g124/exact
```

기존 저장소의 합성 HWPX 두 개를 읽고 각각 변환으로 새 HWP를 만든다. 작업은 각 원본을 Windows 읽기 공유로 열어 쓰기와 이름 변경을 차단하며, 읽기 검사 전후 SHA-256을 대조한다. 합성 특수 개체 사례는 기존 HWP와 HWPX 파일을 그대로 읽는다.

## 기준값과 범위

- `nr17-multipage-nested`의 원본 HWPX `Contents/header.xml`에서 한글·라틴 글꼴 ID 0과 1을 함초롬돋움·함초롬바탕으로 확인했다. `Contents/section0.xml`의 확인 대상 본문·표 글자 모양 ID 0은 글꼴 ID 1을 가리킨다. 원본 및 변환 사본의 모든 비공백 가시 텍스트 런에서 배치 엔진이 함초롬바탕을 보고하는지 확인한다. 선언만 된 함초롬돋움은 가시 런에 나타나지 않아야 한다. 이 값은 배치 엔진의 글꼴 패밀리이며 운영체제의 글자별 대체 글꼴은 검수하지 않았다.
- 두 쪽의 번호, DIP 치수, 표 수, 직접 셀 수를 검사기의 배치 결과와 대조한다. 첫 쪽에는 직접 표와 중첩 표가 있고 둘째 쪽에는 다른 표가 있다. XML에서 독립 확인한 바깥 셀 `(1,0)`, 안쪽 셀 `(0,0)`의 `중첩 셀 🧩` 음절·공백·보충 평면 문자와 UTF-8 범위, 첫 쪽의 셀 영역 안에 있는 배치 글줄을 확인한다.
- `nr17-merged-ltr`의 XML에서 원점 `(0,0)`이 열 두 개를 덮고 두 번째 행에는 `(1,0)`, `(1,1)`이 있음을 확인했다. 검사기는 병합 영역과 직접 셀 영역을 구분하고, 덮인 `(0,1)`의 화면 위치를 병합 원점으로 판정하며 가시 `왼쪽`과 `서식`의 글줄 좌표를 각 셀 경계와 대조한다.
- `object-stories`의 떠 있는 글상자는 HWP·HWPX에서 모두 페이지에 나타나지만 본문 표의 셀 범위에 포함되지 않는다. 결과의 `outOfScope`에 따로 기록한다. 기타 특수 영역, 실제 기관 자료 및 한컴 한글과의 시각 비교는 미검증이다.

## 고정 기준 실행 결과

오프라인 CLI 빌드와 독립 검사기 빌드가 종료 코드 0을 반환했다. 검사기는 합성 양식 두 종류의 HWP·HWPX 쌍과 특수 개체 한 쌍에서 종료 코드 0 및 `PASS`를 기록했다. 세 쪽 모두 793.7067 × 1122.48 DIP였다. 중첩 양식의 1·2쪽 표 수는 2·1, 직접 셀 수는 각 4개였다. 병합 양식은 한 쪽에 표 1개와 직접 셀 2개가 있었고, 병합 영역은 별도였다. 두 양식에서 기존 및 투영 감사 경고는 모두 0건이었고 스캔 상한에 도달하지 않았다. 특수 개체 사례는 두 형식에서 글상자 1개씩을 별도로 기록했다. 검사한 원본과 합성 HWP 사본의 해시는 모두 유지됐다.

| 로컬 산출물 | SHA-256 |
| --- | --- |
| `build/g124/target/x86_64-pc-windows-gnu/debug/jueony-doc.exe` | `b2b49f68af988638cdd5a072f07cc7efb22374d5715100e41e32146c400540b1` |
| `build/g124/build.log` | `5fe8b4610b7158afa631eaa90e9fb2a1781941ee4b74b3197eb6d7f06f8d9170` |
| `build/g124/checker-build.log` | `666041276850a55aef62f5b4659715f2f2668a8f72eb592b54820637f69a019d` |
| `build/g124/exact/result.json` | `4202d7e42121a072c36c4b439a8bd87f1f23d5bf60baef1c90b3eb4e2f05aea4` |
