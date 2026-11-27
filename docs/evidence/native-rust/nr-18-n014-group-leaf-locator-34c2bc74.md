# N014 직속 그룹 Rectangle 읽기 전용 위치 확인

기준은 시험 후보 `34c2bc7440b745d761c5cf150b9fa311a023729b`과 공식 준비 엔진 `ccf528d99a449241` 257패치다. [이전 그룹 조사](nr-18-n014-group-owner-audit-412550c2d.md)는 자식 주소의 부재를, [별도 Line 시료](nr-18-n014-explicit-group-probe-164a114f6.md)는 HWPX 재열기에서 위치와 겹침이 바뀔 수 있음을 확인했다.

34c2가 읽는 `grouped-textbox.hwpx`의 SHA-256은 `344932b4d94ac0b92e136873e9d1178ed001dd7c396f7a29495cb55994f4f3ee`다. ZIP의 `Contents/section0.xml`에서 최상위 `container`는 두 직속 Rectangle을 갖는다. 자식 0의 `instid`는 1038465849이고 글상자 원문은 “그룹 표시”다. 자식 1의 `instid`는 1038505105이고 글상자가 없다. 34c2 시험은 공개 엔진 명령으로 같은 문장의 직속 Rectangle을 추가한다. 화면에서 같은 문장을 찾아도 그룹의 자식 0과 새 직속 개체를 구별할 수 있는지 확인하는 대조군이다. 양형식 실행 결과는 이 정적 조사에 포함하지 않았다.

| 경계 | 확인한 계약 |
| --- | --- |
| 모델 | `ShapeObject::Group.children[0]`에서 유일한 텍스트 보유 Rectangle과 자식 인덱스를 읽을 수 있다. |
| 렌더 Rectangle | 고정 `renderer/layout/shape_layout.rs`의 Group 분기는 자식 순회 인덱스 `_ci`를 주소로 전달하지 않는다. 회전 유무에 관계없이 그리기 호출에 부모의 `section_index`, `para_index`, `control_index`를 전달한다. `RectangleNode`에는 그 세 값과 셀 문맥이 남는다. 원본 자식 인덱스나 `instid`는 남지 않는다. |
| 렌더 글자 | `layout_textbox_content`는 같은 부모 제어 주소에 `CellPathEntry { cell_index: 0, cell_para_index: tb_para_idx, … }`를 붙인다. 이 인덱스는 글상자 내부 문단이며 Group 자식 인덱스를 식별하지 않는다. Group 렌더 하위 트리에서 글자를 볼 수 있지만 원본 자식 경로와 그 글자를 직접 대조할 수 없다. |
| 앱 진입점 | [래퍼 화면 투영](../../../engine/rhwp-wrap/src/rhwp.rs)의 `collect_preview`는 Group에 들어갈 때 선택용 clip을 닫는다. [직속 Rectangle 판정](../../../engine/rhwp-wrap/src/rhwp/objects.rs)은 주어진 본문 제어 자체가 Rectangle이어야 한다. [메뉴 1838](../../../apps/editor-native/src/window_document_view.rs)의 `view_text_box_paragraphs`는 `selected_text_box_paragraphs`로 얻은 직속 소유자와 탭을 승인 뒤 재검증한다. Group 전용 호출자는 없다. |

자식 위치를 렌더 노드 순서나 문구 일치로 만들어 내면, 변환·가려짐·별도 직속 글상자가 있는 경우 출처를 증명할 수 없다. 가장 작은 재착수 조건은 렌더 Rectangle과 해당 글자 런에 **부모 본문 주소와 모델 자식 인덱스**가 함께 전달되고, 양형식 재열기에서 그 주소·완전한 보이는 런·변환·겹침을 대조할 수 있는 것이다. 그 후 앱의 Group 명시 선택이 그 주소를 전달하는 한 읽기 전용 경로에 연결할 수 있다.

제품 API, 메뉴, 저장 스키마 변경은 없다. 준비 매니페스트·엔진 소스와 합성 HWPX XML을 읽고 `git diff --cached --check`만 수행했다.
