# 712b8287 Windows 오프라인 키트

제품 `712b82875b039322459a7eabfe493806d9dd3b45`, 트리 `cce7fade775a0b45d535d2c8a26308a3cb74b68f`, tar SHA-256 `0f74aebc03e2cde9e158e6b7aebf0975f352a4ab952f06d6ed3c6a527041f3ac`. 변경 경로 295개를 Git 블롭과 대조했다. 엔진 `2d33cc40da36477e` 256패치, 준비 및 키트 엔진 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

기존 Windows GNU 캐시에서 `cargo check --release --all-targets` 1분 31초, `cargo build --release --lib --bins` 4분 59초, 모두 `--offline --locked --jobs 1`로 종료 0. 캐시 소스를 복원했고 엔진 매니페스트, 캐시 러너, 원래 잠금 파일, tar와 기존 26b3b61d 키트 지문이 전후 일치했다.

정규 Cargo 직렬 표적은 selection 1건, native_docx_table_copy 2건, native_nested_span_boundary 1건으로 모두 통과했다. 전체 스위트 및 설치 실행은 하지 않았다. 키트는 `build/rhwp-wrap/package-712b8287/offline-kit`, 로그는 상위 디렉터리에 있다.

```text
bf9e508bf6fd4af59be2a14020906fa4d060bc372412b4857a00446be978cc7f  jueony-editor-native.exe
5020181cedb2356972180252eae1a15badc6a30e2dfe0940be95460d99face4e  jueony-doc.exe
96a3421817588478ee3ab1f0609ff119ad2964dc6d983b12ab6dc575a014e8d4  jueony-workspace.exe
307e7f190e5b3961705bb2e17c8c0ba0bae457381ca097ed4f3ae7b6aa630918  package.json
```
