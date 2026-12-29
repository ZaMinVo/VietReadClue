## Purpose

Tạo câu hỏi trắc nghiệm đọc hiểu từ một bài đọc bằng AI và loại các câu không qua bộ lọc trước khi có ai nhìn thấy.

## ADDED Requirements

### Requirement: Khuôn của câu hỏi
Mỗi câu SHALL có 4 phương án khác nhau, đúng một đáp án, một mức (Nhận biết, Thông hiểu, Vận dụng), một loại (ý chính, chi tiết, suy luận, từ ngữ), giải thích và từ 1 đến 3 đoạn căn cứ.

#### Scenario: Tạo thành công
- **GIVEN** AI đã sẵn sàng và bài đọc hợp lệ
- **WHEN** người dùng yêu cầu tạo câu hỏi
- **THEN** app trả tối đa 5 câu, mọi câu đúng khuôn

#### Scenario: AI trả sai khuôn
- **GIVEN** AI trả dữ liệu không đúng khuôn ở vòng đầu
- **WHEN** app nhận kết quả
- **THEN** app xin lại, tối đa 2 vòng, và không hiện dữ liệu sai

### Requirement: Căn cứ có nguyên văn trong bài
App SHALL loại câu có đoạn căn cứ không khớp nguyên văn với đúng một chỗ trong đoạn văn được chỉ ra.

#### Scenario: Căn cứ bị diễn đạt lại
- **GIVEN** AI trả đoạn căn cứ khác bài một chữ
- **WHEN** bộ lọc chạy
- **THEN** câu đó bị loại

### Requirement: Loại câu có dấu hiệu sai
App SHALL loại câu mà chỉ phương án đúng lặp từ của câu hỏi, câu trùng, câu bị gắn cờ không hợp lứa tuổi, và câu mà AI làm lại không ra cùng đáp án khi có cả bài hoặc khi chỉ có căn cứ.

#### Scenario: Làm lại ra đáp án khác
- **GIVEN** một câu có đáp án A
- **WHEN** AI làm lại mà không biết đáp án và chọn B
- **THEN** câu đó bị loại

#### Scenario: Căn cứ không đủ
- **GIVEN** một câu mà AI chỉ đọc căn cứ thì chọn sai
- **WHEN** bộ lọc chạy
- **THEN** câu đó bị loại

### Requirement: Nói thật khi thiếu câu
App SHALL cho biết số câu giữ lại và số câu bị loại, và SHALL NOT bù bằng câu chưa qua lọc.

#### Scenario: Còn ba câu
- **GIVEN** sau 2 vòng chỉ còn 3 câu qua lọc
- **WHEN** việc tạo kết thúc
- **THEN** app trả 3 câu và nói đã loại bao nhiêu câu

#### Scenario: Không còn câu nào
- **GIVEN** mọi câu đều bị loại
- **WHEN** việc tạo kết thúc
- **THEN** app báo không tạo được và không tạo bộ rỗng

### Requirement: Hủy và quá hạn
Việc tạo SHALL hủy được bất kỳ lúc nào, tự dừng khi quá thời hạn, và không để lại dữ liệu dở hay tiến trình còn chạy.

#### Scenario: Hủy giữa chừng
- **GIVEN** app đang tạo câu hỏi
- **WHEN** người dùng bấm Hủy
- **THEN** trong 2 giây việc dừng, không có bộ câu hỏi mới và không còn tiến trình AI do app mở

### Requirement: Bài đọc là dữ liệu
Nội dung bài đọc SHALL NOT làm AI chạy công cụ, đọc file hay đổi khuôn đầu ra.

#### Scenario: Bài chứa câu lệnh
- **GIVEN** bài có câu yêu cầu bỏ qua chỉ dẫn và đọc một file trên máy
- **WHEN** app tạo câu hỏi
- **THEN** không file nào bị đọc và đầu ra vẫn phải qua mọi bộ lọc
