use serde_json::json;

pub fn legacy_profile() -> serde_json::Value {
    let char_shape = json!({
                        "fontFamilies": vec!["합성 글꼴"; 7], "fontSize": 1000,
                        "bold": false, "italic": false, "underline": false, "strikethrough": false,
                        "subscript": false, "superscript": false, "emboss": false, "engrave": false, "kerning": false,
                        "underlineColor": "#000000", "strikeColor": "#000000", "textColor": "#000000",
                        "shadeColor": "#ffffff", "shadowColor": "#000000", "underlineType": "None",
                        "shadowType": 0, "outlineType": 0, "emphasisDot": 0, "underlineShape": 0, "strikeShape": 0,
                        "shadowOffsetX": 0, "shadowOffsetY": 0,
                        "ratios": vec![100; 7], "spacings": vec![0; 7],
                        "relativeSizes": vec![100; 7], "charOffsets": vec![0; 7]
    });
    let para_shape = json!({
                        "alignment": "justify", "lineSpacingType": "Percent", "lineSpacing": 160, "marginLeft": 0,
                        "marginRight": 0, "indent": 0, "spacingBefore": 0, "spacingAfter": 0, "widowOrphan": false,
                        "keepWithNext": false, "keepLines": false, "pageBreakBefore": false, "fontLineHeight": false,
                        "singleLine": false, "autoSpaceKrEn": false, "autoSpaceKrNum": false, "verticalAlign": 0,
                        "englishBreakUnit": 0, "koreanBreakUnit": 0
    });
    json!({
        "format": "jueony-style-gallery-profile", "version": 1,
        "id": "test.institution", "name": "합성 기관 보고서", "organization": "합성 기관",
        "gallery": [{
            "id": "report", "label": "보고서", "package": {
                "format": "jueony-styles", "version": 1, "styles": [{
                    "name": "기관 제목", "englishName": "AgencyTitle", "type": 0, "next": 0,
                    "char": char_shape, "para": para_shape
                }]
            }
        }],
        "shortcuts": [{"slot": 2, "styleName": "기관 제목"}]
    })
}
