//! Bài có sẵn (task 6.2, ADR-0006), đóng vào app lúc biên dịch.

macro_rules! sets {
    ($($name:literal),+ $(,)?) => {
        &[$(include_str!(concat!("../../../content/sets/", $name, ".readclue"))),+]
    };
}

pub(crate) const SETS: &[&str] = sets![
    "01-hat-dau-ben-cua-so",
    "02-chiec-o-cua-ba-xoi",
    "03-thu-vien-tren-xe-dap",
    "04-con-duong-cua-dan-kien",
    "05-con-dieu-khong-chiu-bay",
    "06-nuoc-ben-ngoai-coc",
    "07-ngon-den-ben-do",
    "08-tin-nhan-nghi-hoc",
    "09-vuon-tren-san-thuong",
    "10-dong-ho-chay-nhanh",
];
