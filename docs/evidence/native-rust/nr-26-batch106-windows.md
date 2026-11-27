# Batch 106 Windows verification

Approved base `0fb66a074e22fb6e3bb102457de38696e7f6addb`. The stock application, the stock A021 wrapper diagnostic, and the A022 engine overlay were extracted into independent disposable source trees. All builds ran serially with Windows GNU release, `--locked --offline --jobs 1`, and the existing mutable Cargo target. Each group selected a distinct rhwp codegen configuration so Cargo rebuilt the engine and wrapper from the recorded absolute paths. The official prepared engine was 258, source ID `bc7528ec27af3a28`, manifest SHA-256 `d7bc87b768f4564cd515e2c1bd19cb04301813a932e59514595370046a5a88f2`. Runtime used synthetic files, fresh temporary profiles and the Windows test desktop. Provider cases used synthetic loopback.

## Stock application and DOCX

- Initial source `ebe96a8aca149d31e3a94ebe1e4e9f5bc4b84327`, tree `5211a6d98c51dc28fbee5b6bd7a864da09191ee6`. All nine patches applied in order. Their original SHA-256, applied SHA-256, candidate or raw patch identity, and intermediate source/tree are in `batch106-stock/provenance.jsonl`. Its SHA-256 is `84af91fad33f6d718999ee78710d656cd33d87e17daca52924e30dc4a9f39761`.
- The first isolated application build exited 101 with E0432 at `window_n024_connection_test.rs:2`, unresolved `super::SendMessageW`. Preserved stderr SHA-256 `a9c6d9e0fba3b1bdc8a69dae437a9b037d19a1c7fb4ee2bc8d20979cf5397149`. The independent DOCX owning target linked and ran on that initial source.
- The corrected application source `c608ffaadb9a4db6fec391e569b6fa7ee15628a0`, tree `f723a58a8de6c5d7ca2dc1c10bac79794507b80d`, imports `SendMessageW` directly from Win32 in the test module. The correction touched only that file. The new application linked with stock engine and wrapper `fresh=false`. Application EXE SHA-256 `93a622fe9508030f276e0e5dabe265d7dc7117c23be02bd0750ce914d7126566`. DOCX test EXE SHA-256 `e2b12cc84086ad13056deeb953187d6b61538015452e65c7741f8160232e204f`.

| Scope | Registered exact suffix | Actual count and exit | Result |
| --- | --- | --- | --- |
| G113 | `g113_representative_menu_adds_verified_hwpx_latin_slot` | 1, 0 | Verified HWPX Latin slot |
| N013 | `n013_saved_gallery_basics_leave_spacing_color_and_next_unconfirmed` | 1, 0 | Both formats, unique name and seven font slots/basic defaults. The next-style self-link differs; spacing, color and the full definition remain unconfirmed |
| G129 | `direct_bold_italic_and_single_underline_runs_reopen_without_changing_text_or_approval` | 1, 0 | Direct DOCX formatting, text and approval boundary |
| R12 | `r12_external_workspace_switch_releases_first_cell_read_click` | 1 parent + 1 child, 101 | First panic at `window_model_agent_test.rs:500:68`, `GetWindow(GW_ENABLEDPOPUP)` returns an error with HRESULT 0 and the test unwraps it. The first-click assertion is unconfirmed |
| N016 control | `n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources` | 1 parent + 1 child, 0 | Same-workspace held-source change rejection |
| N024 | `n024_synthetic_connection_follows_win32_owner` | 1 parent + 1 child, 101 | First panic at `window_n024_connection_test.rs:153:13`, owned synthetic consent dialog had no recorded answer within its deadline. The subsequent allow/lifetime branches are unverified |
| A032 | `native_openai_a032_simple_cell_menu` | 1, 0 | Standalone isolated EXE with the Win32 test desktop worker thread. Synthetic HWP/HWPX initial read-only zero-send, late read-only before approval dispatch with no edit, and positive control |
| NR-16 | `nr16_native_tab_items_follow_editor_shortcuts_and_strip_replacement` | 1 parent + 1 child, 0 | Exact `NR-16 VERIFIED: native TabItem names and SelectionItem.IsSelected` marker. Test asserts the new selection and compares the prior/replacement strips |

Stock total 6/8. Full exact names, commands, process counts, exit codes, and stdout/stderr SHA-256 values are in `batch106-stock/results.json` and `batch106-stock-fix/reviewed-results.json`. The latter has SHA-256 `b1d5e1687b8b060b7defe6ddb46845353311deb7b34d2a05c99b94027015f791`.

## A021 stock wrapper diagnostic

Base `0fb66a074e22fb6e3bb102457de38696e7f6addb`, tree `5ede0108b4547f288ac46b5b0b517cc849c95722`, plus the raw wrapper-test-only patch SHA-256 `57303831acaf3e074ae51e3f7a42c24388b5afe4adfa7873e9387b13f22733f0`. Both engine and wrapper artifacts were `fresh=false`. EXE SHA-256 `146a88ca6c98d0d50e207808184eb07ab30a5a102b354e9b8e6b5248d4d2e61c`. Exact `rhwp::header_footer::tests::a021_created_header_screen_run_owner_after_reopen` ran 1 and exited 0.

- HWP retained one row with bit 31 through the edited model, encoding and raw parse. The first Screen run retained its BodySource owner and equal baseline.
- HWPX seed and no-edit control each retained one direct Section1 body `linesegarray` with one bit-31 row in XML and raw parse. Header creation on the captured instance retained that row in the model. The edited archive contained zero direct `linesegarray` elements in that body paragraph before parsing, and raw parse also found zero rows. Screen ownership remained BodySource and the edited baseline changed on reopen. The observed loss is at encoding, before the parser. The test did not record the encoder's individual decision predicates.
- Exact logs and hashes are in `batch106-a021/results.json`. Exit 0 confirms the diagnostic ran successfully. The product round-trip issue remains.

## A022 isolated engine overlay

Source `b3fbcb0d5ef9bf6af8affb141d45517831d82921`, tree `9dc6fb59fc7054c7798ead6f9f3b2eab92ed3fff`. Overlay SHA-256 `9f8798c10646acfbfb6449949a9927f0bbefcdca5f942595da2f8b6aa745a334`. One engine path changed, `src/document_core/commands/header_footer_ops.rs`, from SHA-256 `704e34f396864fad5bdd524c72f3780ead9b446bfd7f307ef559d055ebf76f5d` to `8991b4df37dbc2e00ec9d62a41160566882a58344d937290573ccb99e3796e76`. The audited engine and wrapper artifacts were both `fresh=false`. Isolated app EXE SHA-256 `9a1a8538e59c227d12e2f8de835afec7a2cd478a5e2619b4e01262f4c6587bc7`.

Exact `window::window_model_agent_test::story_creation::native_openai_a022_deletes_only_direct_header_or_footer_both_formats` ran 1 parent and 1 isolated child, both exit 0. Preflight recorded each of the 16 combinations of HWP/HWPX, direct header/footer, and cancel/stale/identical-byte file replacement/apply. The exact completed the preserved inherited-story and source-byte comparisons, save/reopen and single Undo checks. The HWPX header cancel path reached the end with the other cases. This result is scoped to the A022 overlay pair. Stdout SHA-256 `c0f79f3d932b0be8ffe7d50441e5d93d4396e959288a27fd34937b5843500116`, stderr SHA-256 `a022ddc62f8edf79eac1f0458e82d233e497c56746f72a17595072a2e1b25ff1`.

## Preservation

- Each group verified 2,118 engine paths. The official source stayed byte-identical. Stock copies remained byte-identical to the official source, and the A022 copy remained byte-identical to its one-path overlay baseline after runtime.
- 283 prior evidence files rehashed unchanged. The stock and A022 application fixture sets each preserved all 62 files and the stock N016 control preserved all 8 copied fixture inputs.
- The raw roots are `build/nr26/batch106-stock`, `build/nr26/batch106-stock-fix`, `build/nr26/batch106-a021`, and `build/nr26/batch106-a022`. The index `build/nr26/batch106-raw-sha256.json` hashes 209 records, SHA-256 `e1a283119cec29cf733774e15675eacfc7208322546e700fb943cfe9890261ab`. The product archive and executable hashes are in the corresponding receipts.
