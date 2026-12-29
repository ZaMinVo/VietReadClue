## Context

Hành vi tại `d0a6ba8`, đã chạy trên bản sao tạm:

| Thao tác | Kết quả hiện tại |
| --- | --- |
| Ngoài khu người lớn, `DeleteDocument` một bài kèm sẵn đã có 1 câu trả lời | `Done(Unit)`; 10 bộ còn 9, số câu đã trả lời từ 1 về 0 |
| Duyệt đủ 5 câu, xuất, bấm sửa 1 câu nhưng giữ nguyên nội dung, rời khu người lớn, nhập lại file | Từ 0 bộ học sinh thấy thành 1 bộ `AdultApproved` 5/5 |
| Như trên nhưng nhập trong khu người lớn | Cũng thành `AdultApproved` 5/5 dù chưa ai duyệt lại |

Nguyên nhân:

- `adult_only` (`crates/rc-service/src/lib.rs`) không có `DeleteDocument` vì lệnh này dùng chung cho mọi bài, và `Store::delete_document` không xem nguồn bài.
- `Store::import_set` gọi `approve()` khi thấy bộ cùng nội dung, ở cả hai khu.

Giao diện hiện chỉ có nút nhập `.readclue` trong khu người lớn, nên đường của học sinh mới tới được qua lõi. Đường trong khu người lớn thì bấm được ngay hôm nay.

## Goals / Non-Goals

**Goals:** lõi tự chặn, không dựa vào giao diện; không thêm lệnh, loại lỗi hay cột mới.

**Non-Goals:** xem mục "Không làm" trong `proposal.md`.

## Decisions

### API

`DeleteDocument` giữ nguyên hình dạng.

| Trường hợp | Kết quả |
| --- | --- |
| `id` không tồn tại, ở cả hai khu | `Failed(NotFound)` |
| Bài có `source = Bundled`, ngoài khu người lớn | `Failed(AdultRequired)`, `retryable = false`, không đổi dữ liệu |
| Bài có `source = Bundled`, trong khu người lớn | `Done(Unit)`, xóa cả bộ câu hỏi và bài làm |
| Bài có nguồn khác, ở cả hai khu | `Done(Unit)`, như hiện nay |

`DocumentSummary` thêm một trường:

```rust
pub struct DocumentSummary {
    pub id: DocumentId,
    pub title: String,
    pub words: u32,
    pub sets: u32,
    pub source: SourceKind, // mới
}
```

`ImportSet` giữ nguyên hình dạng.

| Trường hợp | Kết quả |
| --- | --- |
| Chưa có bộ cùng nội dung | `Done(SetSummary)`, tạo bộ mới, như hiện nay |
| Đã có bộ cùng nội dung, `origin` khác `AiDraft` | `Done(SetSummary)` của bộ đó, không đổi gì |
| Đã có bộ cùng nội dung, `origin = AiDraft`, trong khu người lớn | `Done(SetSummary)` với `origin = AiDraft`, `approved` như cũ, không đổi gì |
| Đã có bộ cùng nội dung, `origin = AiDraft`, ngoài khu người lớn | `Failed(AdultRequired)`, `retryable = false`, không đổi gì |
| File hỏng, quá lớn, phiên bản mới hơn | Lỗi như hiện nay |

"Cùng nội dung" giữ định nghĩa hiện có của `same_content`.

### Nhận biết bài kèm sẵn bằng `document.source`

Không dùng `SetOrigin::Bundled`: người lớn sửa một câu thì bộ đổi sang `AiDraft` rồi `AdultApproved`, và một bài có thể có nhiều bộ. `document.source` không đổi. Bài người lớn đã xóa rồi nhập lại từ file có nguồn `SetFile`, nên được coi là bài nhập.

### Trả `source` thay vì `can_delete`

`source` cố định, nên vào hay rời khu người lớn không phải tải lại danh sách để hiện đúng nút.

### Bỏ hẳn việc tự duyệt khi nhập

Bộ còn câu chờ thì không xuất được. Vậy bộ cùng nội dung với file mà đang chờ là do người lớn đưa về chờ sau khi xuất; giữ quyết định đó luôn đúng. Phương án chỉ chặn học sinh bị loại vì người lớn nhập nhầm vẫn duyệt cả bộ mà không biết.

Dùng `AdultRequired` thay vì `NotAllApproved { pending }` vì bộ nháp có thể có 0 câu chờ (mọi câu đều bị bỏ), và học sinh không cần biết số câu của bản nháp.

### Giao diện (Trang)

- Danh sách "Bài đọc đã lưu": ngoài khu người lớn, bài có `source = Bundled` không có nút "Xóa"; các bài khác như cũ.
- Trong khu người lớn, bài kèm sẵn có nút "Xóa". Bước xác nhận ghi: "Bài kèm sẵn sẽ không tự hồi lại. Bài làm của bài này cũng bị xóa."
- Rời khu người lớn thì bỏ bước xác nhận xóa đang mở.
- `DeleteDocument` thất bại thì bỏ bước xác nhận, giữ bài trong danh sách và hiện lỗi `AdultRequired` có sẵn.
- Nhập file trả bộ `AiDraft` thì ghi "Bộ này đang chờ duyệt. Nhập file không thay đổi trạng thái duyệt.", không ghi "Đã nhập".

## Risks / Trade-offs

- Khu người lớn chỉ là tự xác nhận tuổi, nên học sinh cố ý vẫn vào được. Change này ngăn xóa nhầm, không phải hàng rào bảo mật.
- Sửa nội dung thật rồi nhập lại file cũ vẫn tạo một bộ riêng theo bản cũ, đã duyệt (đã chạy). File được coi là đã duyệt lúc xuất; muốn thu hồi file đã phát cần thiết kế khác.
- Ba test trong `crates/rc-service/tests/bundled.rs` và hàm `skip_bundled` trong `tests/support/mod.rs` đang xóa bài kèm sẵn ngoài khu người lớn. Đã thử trên bản tạm: chặn xong thì ba test đó đỏ. Người kiểm thử phải cho chúng vào khu người lớn trước khi xóa.

## Migration Plan

Không đổi cơ sở dữ liệu. Quay lại bằng cách revert commit; dữ liệu do bản mới ghi vẫn mở được bằng bản cũ.
