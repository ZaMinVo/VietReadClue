/// Văn bản mẫu ~1.500 từ tiếng Việt (tự viết cho bước thử B3, không dùng nguồn ngoài).
pub const EVIDENCE_QUOTE: &str = "Mỗi buổi sáng, khi sương còn vương trên những tán cây bàng ven hồ, người dân trong khu phố lại rủ nhau đi bộ quanh đường đất nhỏ. Không khí trong lành giúp đầu óc tỉnh táo hơn trước giờ học và giờ làm.";

pub const QUESTION_STEM: &str = "Theo đoạn văn, lợi ích chính của việc đi bộ buổi sáng ven hồ đối với người dân trong khu phố là gì?";

pub const QUESTION_OPTIONS: [&str; 4] = [
    "Giúp rèn luyện thể lực để tham gia giải chạy của thành phố.",
    "Giúp đầu óc tỉnh táo hơn trước giờ học và giờ làm nhờ không khí trong lành.",
    "Giúp tránh kẹt xe vào giờ cao điểm buổi sáng.",
    "Giúp bán thêm hàng rong cho người đi tập thể dục.",
];

pub const CORRECT_OPTION_INDEX: usize = 1;

const BASE_PARAGRAPHS: &[&str] = &[
    "Mỗi buổi sáng, khi sương còn vương trên những tán cây bàng ven hồ, người dân trong khu phố lại rủ nhau đi bộ quanh đường đất nhỏ. Không khí trong lành giúp đầu óc tỉnh táo hơn trước giờ học và giờ làm. Trẻ em đi học ngang qua thường dừng lại một chút để ngắm mặt nước phẳng lặng in bóng mây trắng.",
    "Khu phố cũ nằm cạnh một hồ nước nhỏ không lớn lắm, nhưng từ lâu đã trở thành điểm hẹn quen thuộc của cả xóm. Vào những ngày trời mát, các cụ lớn tuổi thường ngồi trên băng ghế đá kể chuyện ngày xưa, còn thanh niên thì chạy bộ vòng quanh bờ kè. Nhờ có khoảng không gian xanh này, nhịp sống nơi đây chậm rãi và dễ chịu hơn hẳn so với những tuyến phố đông đúc bên ngoài.",
    "Từ năm ngoái, tổ dân phố bắt đầu phát động phong trào giữ gìn vệ sinh quanh hồ. Mỗi sáng chủ nhật, học sinh lớp sáu đến lớp chín lại mang theo bao tay và túi giấy để nhặt rác dọc lối đi. Nhiều hộ gia đình còn tự nguyện trồng thêm hoa giấy và cây xanh trước cửa nhà, làm cho con ngõ nhỏ thêm rực rỡ mỗi khi nắng lên.",
    "Cô Lan, giáo viên dạy ngữ văn ở trường trung học gần đó, thường khuyến khích học sinh quan sát đời sống xung quanh để làm tư liệu viết bài. Cô dặn rằng một bài văn hay không cần dùng nhiều từ ngữ hoa mỹ, mà cần những chi tiết chân thật như tiếng chổi tre quét lá lúc rạng sáng hay mùi cà phê phin thoang thoảng từ quán nhỏ đầu đường.",
    "Vào buổi chiều muộn, khi ánh nắng chuyển dần sang màu vàng nhạt, mặt hồ lại đông vui trở lại. Những chú chim sẻ sà xuống bãi cỏ tìm thức ăn, còn mấy em nhỏ thì thả diều ở bãi đất trống phía tây. Tiếng cười giòn tan hòa cùng tiếng gió thổi qua hàng tre tạo nên một bức tranh yên bình hiếm có giữa lòng đô thị.",
    "Không chỉ là nơi thư giãn, hồ nước còn gắn liền với nhiều bài học về môi trường mà học sinh được tìm hiểu trong giờ sinh học và địa lí. Các em học cách nhận biết mực nước theo mùa, hiểu vì sao cần bảo vệ lớp thực vật ven bờ để hạn chế xói mòn, và biết rằng mỗi mảnh rác nhỏ bỏ đúng nơi quy định đều góp phần giữ nguồn nước sạch hơn.",
    "Một lần, cơn mưa rào bất ngờ ập xuống giữa buổi chiều khiến nước ở vài đoạn đường trũng dâng lên nhanh chóng. Tuy vậy, nhờ người dân đã khơi thông cống rãnh từ trước và giữ cho bờ hồ không bị lấn chiếm, nước rút rất nhanh sau khi tạnh mưa. Qua sự việc đó, ai cũng thấm thía rằng sự chung tay của cả cộng đồng luôn mang lại hiệu quả thiết thực.",
    "Cuối tuần, thư viện nhỏ ở nhà văn hóa mở cửa đón học sinh đến đọc sách miễn phí. Giá sách không quá nhiều nhưng được sắp xếp gọn gàng theo từng chủ đề: khoa học tự nhiên, lịch sử Việt Nam, truyện ngắn thiếu nhi và kỹ năng tự học. Minh và nhóm bạn thường chọn ngồi cạnh cửa sổ nhìn ra hàng cây, vừa đọc vừa ghi chép những ý chính vào sổ tay.",
    "Khi đọc một văn bản dài, việc gạch chân hoặc đánh dấu những câu làm căn cứ giúp người đọc nhớ lâu và suy luận chính xác hơn. Thay vì chỉ đọc lướt qua thật nhanh, các em được tập đặt câu hỏi: tác giả muốn nói điều gì, chi tiết nào chứng minh cho nhận xét đó, và liệu có cách hiểu nào khác hợp lý hơn hay không.",
    "Cứ như thế, từng buổi sáng bình dị và từng trang sách nhỏ đã lặng lẽ nuôi dưỡng tình yêu với tiếng Việt trong lòng thế hệ trẻ. Những câu chuyện gần gũi về khu phố, hàng cây và mặt hồ khiến việc học đọc hiểu trở nên tự nhiên, nhẹ nhàng và gắn bó hơn với cuộc sống hằng ngày.",
];

/// Tạo văn bản tiếng Việt khoảng 1.500 từ (tính theo khoảng trắng).
pub fn build_passage_1500_words() -> String {
    let mut out = String::new();
    let mut words = 0usize;
    let mut section = 1usize;

    while words < 1500 {
        let start_idx = if section == 1 { 0 } else { 1 };
        for (idx, para) in BASE_PARAGRAPHS.iter().enumerate().skip(start_idx) {
            if section == 1 && idx == 0 {
                // Giữ nguyên đoạn đầu để câu căn cứ khớp chính xác một lần.
                out.push_str(para);
            } else {
                if !out.is_empty() {
                    out.push_str("\n\n");
                }
                if idx == start_idx {
                    out.push_str(&format!("[Phần {}] ", section));
                }
                out.push_str(para);
            }
            words = out.split_whitespace().count();
            if words >= 1500 {
                break;
            }
        }
        section += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passage_has_at_least_1500_words() {
        let text = build_passage_1500_words();
        let count = text.split_whitespace().count();
        assert!(count >= 1500, "Chỉ có {count} từ");
    }

    #[test]
    fn evidence_quote_matches_once() {
        let text = build_passage_1500_words();
        let matches: Vec<_> = text.match_indices(EVIDENCE_QUOTE).collect();
        assert_eq!(matches.len(), 1, "Căn cứ phải khớp đúng 1 lần, thấy {}", matches.len());
    }
}
