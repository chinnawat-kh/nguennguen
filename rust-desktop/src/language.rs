#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Language {
    #[default]
    Thai,
    English,
}

impl Language {
    pub fn text(self, thai: &str) -> &str {
        if self == Self::Thai {
            return thai;
        }
        match thai {
            "รายรับและรายจ่ายย้อนหลัง 6 เดือน" => {
                "Income and expenses over 6 months"
            }
            "ยังไม่มีรายการในช่วงนี้" => {
                "No transactions in this period"
            }
            "รายรับ" => "Income",
            "รายจ่าย" => "Expense",
            "วันที่" => "Date",
            "ประเภท" => "Type",
            "หมวดหมู่" => "Categories",
            "จำนวนเงิน (บาท)" => "Amount (THB)",
            "หมายเหตุ" => "Note",
            "ตั้งค่า" => "Settings",
            "ธีมมืด" => "Dark theme",
            "ส่งออก Excel (.xlsx)" => "Export Excel (.xlsx)",
            "บันทึกไฟล์สำรอง JSON" => "Save JSON backup",
            "กู้คืน JSON ลงในสำเนาใหม่" => {
                "Restore JSON into a new copy"
            }
            "เปิดฐานข้อมูลก่อนใช้เครื่องมือส่งออกหรือกู้คืน" => {
                "Open a database to export or restore data"
            }
            "ปิด" => "Close",
            "กู้คืนข้อมูลลงในสำเนาใหม่" => {
                "Restore into a new copy"
            }
            "ยกเลิก" => "Cancel",
            "เลือกที่บันทึก" => "Choose destination",
            "เปิดสำเนาที่กู้คืนแล้ว" => {
                "Restored copy opened"
            }
            "แก้ไขรายการ" => "Edit transaction",
            "เพิ่มรายการใหม่" => "New transaction",
            "รายการนี้มีการเปลี่ยนแปลงที่ยังไม่ได้บันทึก" => {
                "This transaction has unsaved changes."
            }
            "กรอกต่อ" => "Keep editing",
            "ทิ้งการเปลี่ยนแปลง" => "Discard changes",
            "เลือกหมวดหมู่" => "Select a category",
            "วันที่ (YYYY-MM-DD)" => "Date (YYYY-MM-DD)",
            "บันทึก" => "Save",
            "ลบรายการนี้หรือไม่?" => "Delete this transaction?",
            "รายการจะถูกนำออกจากสำเนาที่กำลังแก้ไข" => {
                "The transaction will be removed from the editable copy."
            }
            "ลบรายการ" => "Delete transaction",
            "แก้ไขหมวดหมู่" => "Edit category",
            "เพิ่มหมวดหมู่" => "Add category",
            "ลบหมวดหมู่นี้หรือไม่?" => {
                "Delete this category?"
            }
            "รายการเดิมจะยังอยู่และจะแสดงว่าไม่มีหมวดหมู่" => {
                "Existing transactions will remain uncategorized."
            }
            "ลบหมวดหมู่" => "Delete category",
            "ตั้งค่างบประมาณรายเดือน (บาท)" => {
                "Set monthly budget (THB)"
            }
            "เปลี่ยนไฟล์" => "Open another file",
            "ภาพรวม" => "Overview",
            "รายการทั้งหมด" => "Transactions",
            "ดำเนินการไม่สำเร็จ วางเมาส์เพื่อดูรายละเอียด" => {
                "Action failed. Hover for details."
            }
            "เริ่มดูรายรับและรายจ่าย" => {
                "Get started"
            }
            "เลือกสำเนาไฟล์ nguennguen.sqlite จากแอปเดิม" => {
                "Choose a copy of nguennguen.sqlite from the original app."
            }
            "เปิดไฟล์ฐานข้อมูล" => "Open database",
            "ภาพรวมการเงิน" => "Financial overview",
            "สำเนาสำหรับแก้ไข" => "Editable copy",
            "อ่านอย่างเดียว" => "Read-only",
            "หมวดหมู่รายจ่าย" => "Expense categories",
            "หมวดหมู่รายรับ" => "Income categories",
            "แก้ไข" => "Edit",
            "ลบ" => "Delete",
            "ยอดคงเหลือ" => "Balance",
            "งบประมาณวันนี้" => "Daily budget",
            "งบประมาณสัปดาห์นี้" => "Weekly budget",
            "งบประมาณรายเดือน" => "Monthly budget",
            "งบประมาณรายปี (ประมาณการ)" => {
                "Annual budget estimate"
            }
            "ตั้งงบ" => "Set budget",
            "ใช้เกินงบช่วงนี้" => "Over budget for this period",
            "เดือนนี้ยังไม่ได้ตั้งงบประมาณ" => {
                "No monthly budget set"
            }
            "ค่าใช้จ่ายตามหมวดหมู่" => {
                "Expenses by category"
            }
            "ไม่มีหมวดหมู่" => "Uncategorized",
            "ยังไม่มีข้อมูลรายจ่าย" => "No expenses",
            "เพิ่มรายการ" => "Add transaction",
            "สร้างสำเนาสำหรับแก้ไข" => {
                "Create editable copy"
            }
            "ค้นหา" => "Search",
            "วันที่ หมวดหมู่ หรือหมายเหตุ" => {
                "Date, category, or note"
            }
            "ล้างคำค้น" => "Clear search",
            "ทั้งหมด" => "All",
            "ทุกช่วงเวลา" => "All time",
            "ทุกหมวดหมู่" => "All categories",
            "จาก" => "From",
            "ถึง" => "To",
            "กรอกวันที่จริงในรูปแบบ YYYY-MM-DD" => {
                "Enter a valid date in YYYY-MM-DD format."
            }
            "วันที่เริ่มต้นต้องไม่เกินวันที่สิ้นสุด" => {
                "The start date must be on or before the end date."
            }
            "เรียงตาม" => "Sort by",
            "ไฟล์นี้ยังไม่มีรายการ" => {
                "This file has no transactions."
            }
            "ไม่พบรายการ · ล้างตัวกรอง" => {
                "No matches · Clear filters"
            }
            "ก่อนหน้า" => "Previous",
            "ถัดไป" => "Next",
            "ล่าสุดก่อน" => "Newest first",
            "เก่าสุดก่อน" => "Oldest first",
            "จำนวนเงินมากไปน้อย" => "Highest amount first",
            "จำนวนเงินน้อยไปมาก" => "Lowest amount first",
            "วันนี้" => "Today",
            "สัปดาห์นี้" => "This week",
            "เดือนนี้" => "This month",
            "ปีนี้" => "This year",
            "ปฏิทิน" => "Calendar",
            "เดือนก่อน" => "Previous month",
            "เดือนถัดไป" => "Next month",
            "กรอกจำนวนเงินมากกว่า 0 และใช้ทศนิยมไม่เกิน 2 ตำแหน่ง" => {
                "Enter an amount greater than zero with at most two decimal places."
            }
            "หมายเหตุต้องไม่เกิน 500 ตัวอักษร" => {
                "Notes must be 500 characters or fewer."
            }
            "เลือกประเภทรายการ" => "Choose a transaction type.",
            "เลือกหมวดหมู่ให้ตรงกับประเภทรายการ" => {
                "Choose a category matching the transaction type."
            }
            "ไม่พบรายการที่จะบันทึก" => {
                "The transaction no longer exists."
            }
            "เปิดสำเนาสำหรับแก้ไขก่อน" => {
                "Open an editable copy first."
            }
            "ไม่พบรายการที่จะลบ" => {
                "The transaction no longer exists."
            }
            "กรอกชื่อหมวดหมู่ 1–100 ตัวอักษร" => {
                "Enter a category name of 1–100 characters."
            }
            "ไม่พบหมวดหมู่ที่จะบันทึก" => {
                "The category no longer exists."
            }
            "กรอกงบประมาณตั้งแต่ 0 บาทและใช้ทศนิยมไม่เกิน 2 ตำแหน่ง" => {
                "Enter a nonnegative budget with at most two decimal places."
            }
            "ไม่พบเดือนสำหรับตั้งงบประมาณ" => {
                "The budget month could not be determined."
            }
            "จำนวนรายการเกินความจุแผ่นงาน Excel" => {
                "The number of transactions exceeds the worksheet limit."
            }
            "จำนวนเงินในไฟล์สำรองไม่ถูกต้อง" => {
                "The backup contains an invalid amount."
            }
            "ไฟล์นี้ไม่ใช่ไฟล์สำรอง NguenNguen เวอร์ชัน 1" => {
                "This is not a NguenNguen version 1 backup."
            }
            "ไฟล์สำรองมีรายการมากเกินไป" => {
                "The backup contains too many records."
            }
            "หมวดหมู่ในไฟล์สำรองไม่ถูกต้อง" => {
                "The backup contains an invalid category."
            }
            "ธุรกรรมในไฟล์สำรองไม่ถูกต้อง" => {
                "The backup contains an invalid transaction."
            }
            "งบประมาณในไฟล์สำรองไม่ถูกต้อง" => {
                "The backup contains an invalid budget."
            }
            "ไฟล์สำรองต้องไม่เกิน 50 MB" => {
                "The backup must be no larger than 50 MB."
            }
            "พาธไม่ถูกต้อง" => "Invalid file path.",
            "Rust Preview ต้องใช้ฐานข้อมูล schema 3 จาก NguenNguen v1.5.0" => {
                "Rust Preview requires a schema 3 database from NguenNguen v1.5.0."
            }
            value => value,
        }
    }

    pub fn choose(self, thai: &'static str, english: &'static str) -> &'static str {
        match self {
            Self::Thai => thai,
            Self::English => english,
        }
    }
}
