# Đối chiếu yêu cầu `add-readclue-mvp` với mã trên `main`

Đối chiếu ngày 31/12/2026 tại commit `aac2ca6`, cập nhật 02/01/2027 sau khi #15 merge (`65194ee`), và sau #26, #27 (`191a064`; chỉ sửa phần riêng tư, không đối chiếu lại các yêu cầu khác). Số test đo tại `aac2ca6`: `cargo test --locked --workspace` trên macOS: 284 đạt, 0 trượt, 7 bỏ qua (các bài cần AI thật).

Trạng thái: **đạt** (mã và test tự động phủ yêu cầu), **đạt một phần**, **thiếu**, **hoãn theo ADR**, **cần người**.
"Đạt" không có nghĩa là đã thử tay trên app thật: chưa có lần bấm thử tay nào được ghi lại.

| Trạng thái | Số yêu cầu |
| --- | --- |
| đạt | 26 |
| đạt một phần | 2 |
| thiếu | 0 |
| hoãn theo ADR | 2 |
| cần người | 2 |
| **Tổng** | **32** |

Đường dẫn dưới đây nằm trong `crates/`. Dạng `file:dòng tên_test` là test; dòng ghi "mã" là chỗ cài đặt.

## document-import

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Nhập từ ba nguồn | đạt | `rc-import/tests/import.rs:37 photo_of_a_page_becomes_a_draft_that_asks_for_checking`, `:50 pdf_with_a_text_layer_becomes_a_draft`, `:160 cancel_stops_recognition_within_two_seconds`; `rc-app/tests/pr_def_and_fixes.rs:735 dropping_image_file_imports_it_on_import_tab`. Bổ sung từ #15 (`65194ee`): giữ đúng nguồn khi dán đè, hỏi trước khi file mới ghi đè bản nháp. Chưa thử kéo ảnh chụp sách thật. |
| Từ chối file không dùng được | đạt | `rc-import/tests/import.rs:71 scanned_pdf_has_no_text`, `:76 locked_pdf_is_reported_as_locked`, `:107 file_over_ten_megabytes_is_refused_unread`, `:121 broken_and_cut_off_files_are_corrupt`; câu báo: `rc-app/tests/shell.rs:12 every_error_kind_has_vietnamese_message_and_next_step` |
| Chuẩn hóa chữ tiếng Việt | đạt | `rc-import/tests/import.rs:81 legacy_font_pdf_is_flagged_as_garbled`, `:173 pasted_nfd_text_is_normalized_and_length_is_flagged`; `rc-app/tests/import.rs:87` |
| Giới hạn độ dài bài đọc | đạt | `rc-accept/src/contract.rs:327 failed_job_leaves_no_data` (149, 150, 1500, 1501 từ, chạy trên lõi thật qua `contract_real`); câu báo: mã `rc-app/src/strings.rs:61` |

## harness-access

Các test dùng CLI giả, máy chủ giả và kho khóa giả. Chưa thử đăng nhập, đăng xuất hay lưu khóa với tài khoản và Keychain thật qua giao diện.

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Chỉ trong khu người lớn | đạt | `rc-fake/tests/fake.rs:111 adult_area_and_consent_are_required`; `rc-service/tests/review.rs:195` (rời khu người lớn thì hủy) |
| Không giữ thông tin đăng nhập của CLI | đạt một phần | `rc-ai/tests/auth.rs:97 auth_sign_in_runs_vendor_login_in_terminal_and_waits_for_status`; `rc-app/tests/pr_def_and_fixes.rs:629 cli_not_installed_shows_install_instructions`; thiếu test cho kịch bản CLI không trả lời thì trạng thái ghi "Chưa rõ" |
| Đồng ý trước khi gửi | đạt | `rc-app/tests/adult.rs:99 adult_never_sends_generate_quiz_without_consent`, `:212`; `rc-service/tests/review.rs:200` (rút đồng ý thì hủy); `rc-service/tests/service.rs:306` |
| Chỉ gửi bài đã che số | đạt | `rc-ai/tests/mask.rs:57-253`; `rc-ai/tests/pipeline.rs:214`, `:227`; `rc-service/tests/preview.rs:9` |
| Khóa API trong kho khóa | đạt | mã `rc-ai/src/secrets.rs`; `rc-service/tests/system.rs:11 api_key_engine_follows_the_stored_key`; `rc-app/tests/pr_def_and_fixes.rs:429` (khóa bị từ chối), `:465`, `:513` (xóa khóa); `rc-contract/tests/contract.rs:29` |

## learning-analytics

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Tỉ lệ đúng theo mức và loại | đạt | `rc-core/src/stats.rs:66 nine_is_not_enough_ten_is`, `:94 reviews_do_not_change_rates`; `rc-app/tests/progress.rs:19` |

## local-model

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Tải khi được đồng ý | hoãn theo ADR | ADR-0008: không tải mô hình trong đợt này |
| Tạo câu khi không có mạng | hoãn theo ADR | ADR-0008 |
| Không đạt thì không phát hành | đạt | Đọc mã, chưa có test riêng: engine trên máy trả `NotInThisBuild` (`rc-service/src/lib.rs:303`, `:583`); `rc-app` không có nút tải mô hình |

## mistake-review

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Lịch ôn câu sai | đạt | `rc-core/src/schedule.rs:75`, `:86`, `:92`; `rc-service/tests/service.rs:103 first_answer_stands_and_mistakes_follow_the_schedule` |
| Đảo phương án | đạt | `rc-core/src/schedule.rs:105 option_order_differs_from_previous_and_keeps_items`; dùng ở mã `rc-service/src/store.rs:843` |

## question-set-exchange

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Duyệt từng câu | đạt | `rc-service/tests/service.rs:52 drafts_stay_in_the_adult_area_until_every_question_is_approved`, `:72`; `rc-app/tests/adult.rs:141`. Lưu ý ngoài spec: màn duyệt không hiện bài đọc và căn cứ (xem cuối trang). |
| Nhập file an toàn | đạt | `rc-core/src/setfile.rs:461`, `:472 hand_edits_are_rejected`; `rc-service/tests/service.rs:183` (nhập lại), `:240 broken_import_leaves_nothing`; `rc-app/tests/pr_def_and_fixes.rs:791`; `rc-main/tests/flow.rs:65` |
| Nhãn nguồn câu hỏi | đạt | `rc-app/tests/pr_def_and_fixes.rs:651`, `:677`, `:701`; mã `rc-app/src/practice/mod.rs:767`. Kịch bản "tạo trên máy học sinh" cần mô hình trên máy, đang hoãn. |

## quiz-generation

Kiểm bằng engine giả. Chất lượng câu hỏi với AI thật bằng mã sản phẩm chưa đo.

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Khuôn của câu hỏi | đạt | `rc-ai/tests/pipeline.rs:79 pipeline_returns_five_after_two_blind_checks`, `:116` |
| Căn cứ có nguyên văn | đạt | `rc-core/src/filter/tests.rs:46-249`; `rc-ai/tests/pipeline.rs:144` |
| Loại câu có dấu hiệu sai | đạt | `rc-ai/tests/pipeline.rs:144 pipeline_drops_paraphrases_wrong_answers_and_unsuitable_content`; `rc-core/src/filter/tests.rs` phủ đủ 8 `DropReason` |
| Nói thật khi thiếu câu | đạt | `rc-ai/tests/pipeline.rs:172`; không còn câu nào thì báo lỗi, không tạo bộ rỗng: `:144`, `:268` |
| Hủy và quá hạn | đạt | `rc-ai/tests/pipeline.rs:196`; `rc-ai/tests/cli.rs:306`, `:351`; `rc-fake/tests/fake.rs:375` |
| Bài đọc là dữ liệu | đạt | `rc-ai/tests/cli.rs:69`, `:176`; `rc-accept/tests/privacy.rs:270`. Canary với AI thật (`rc-accept/tests/canary_real.rs`) bị bỏ qua, không chạy trong lần đối chiếu này. |

## reading-practice

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Có bài ngay khi mở | cần người | Mở là có bài kèm sẵn (`rc-app/tests/shell.rs:66`), nhưng spec đòi bài **đã được giáo viên duyệt**. `content/README.md`: chủ dự án duyệt 10 bài, 90 câu ngày 29/12/2026; **chưa có giáo viên nào được ghi nhận**. |
| Trả lời và xem căn cứ | đạt | `rc-app/tests/practice.rs:26`, `:67`; `rc-app/tests/pr_c_fixes.rs:196` (cuộn tới căn cứ); `rc-service/tests/service.rs:103` |
| Đổi mức theo kết quả | đạt | `rc-core/src/level.rs:81-152` |
| Báo câu sai | đạt | `rc-app/tests/practice.rs:140`; `rc-service/tests/service.rs:131 reported_question_is_not_asked_again` |
| Dùng được với bộ gõ và bàn phím | cần người | Bàn phím có test (`rc-app/tests/practice.rs:67`). Telex, VNI thật và VoiceOver **chưa thử** (`docs/spikes/egui.md`). |

## student-data

| Yêu cầu | Trạng thái | Bằng chứng |
| --- | --- | --- |
| Dữ liệu ở lại trên máy | đạt một phần | `rc-accept/tests/privacy.rs:78 student_practice_review_and_statistics_open_no_connection`. Nhập qua giao diện và kết nối trễ tới 10 giây đã có test (#27). Còn hở (`docs/qa/privacy.md`, "Chưa kiểm"): app thật lúc làm bài chưa đo (mới đo mở và để yên, #26), kết nối trễ hơn 10 giây. |
| Xuất và xóa bài làm | đạt | `rc-app/tests/progress.rs:46 progress_export_and_confirmed_delete_student_data`; `rc-service/tests/service.rs:145`, `:164`; `rc-service/tests/review.rs:371` |
| Không mất bài khi app dừng đột ngột | đạt | `rc-service/tests/service.rs:349 force_close_does_not_lose_an_answer` |

## Còn thiếu: làm được không cần người dùng

Mỗi mục một PR nhỏ. Người phụ trách là đề xuất.

| # | Việc | Phụ trách | Cách kiểm |
| --- | --- | --- | --- |
| 2 | README, hướng dẫn, thông báo riêng tư, danh sách giới hạn (7.4) | Hùng BE | Người khác làm theo từ bản sao sạch, không bước nào thiếu |
| 3 | Đóng gói `.app` chưa ký, mã kiểm, cách quay lui (phần không cần chứng chỉ của 7.2) | An DevOps | Dựng từ bản sao sạch, mở được, `shasum -c` |
| 5 | Xem kết nối mạng của app thật khi làm bài (6.4); mở và để yên đã đo (#26) | Cần người bấm app theo các bước ở `docs/qa/privacy.md` | Ghi lại công cụ, PID, thời gian và kết quả vào `docs/qa/privacy.md` |
| 6 | Test chứng minh không có nút tải mô hình | Trang FE | Thêm nút tạm thấy test đỏ |
| 7 | Người làm giao diện đối chiếu `rc-contract` với `design.md` mục 2 và ký (2.2) | Trang FE | Nhận xét duyệt ghi trên PR |
| 8 | Ghi kết quả B3, B4 vào kế hoạch; cập nhật trạng thái ADR-0001 (1.6) | Huy Lead | Mỗi ngưỡng ghi số đo hoặc ghi "chưa đo" |
| 9 | Bản nháp báo cáo rủi ro release (7.5), chưa trình duyệt | Bảo QA | Mỗi dòng "Định nghĩa hoàn thành" có bằng chứng hoặc ghi còn thiếu |

## Còn thiếu: cần người dùng

- Giáo viên duyệt 10 bài (ghi tên, ngày) và kiểm sự kiện trong các bài 1, 4, 5, 6 (6.2).
- Giáo viên chấm 30 bài do AI tạo (1.2, 7.1).
- Chỉ định một API key để thử engine API key; cho phép chạy lại canary với AI thật.
- Thử tay: Telex, VNI, VoiceOver (1.3); bấm thử cả app, gồm xóa bài đọc ở hai khu (6.1).
- Ảnh chụp sách thật để đo OCR (1.4).
- Tài khoản Apple Developer và máy Mac thứ hai (1.5, 7.2).
- Hỏi điều khoản dùng gói cá nhân (ADR-0003).
- Dùng thử với 5 học sinh, 2 giáo viên, có phụ huynh đồng ý (7.3); duyệt release (7.5).
- Quyết định: màn duyệt của người lớn hiện chỉ có câu hỏi, đáp án, giải thích và chỉ sửa được câu hỏi, giải thích. Có thêm bài đọc và căn cứ không? Đây là đổi hành vi nên cần duyệt trước khi làm.
