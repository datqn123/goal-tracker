use crate::db::DbError;

pub fn map_db_error(err: DbError) -> String {
    match err {
        DbError::Sqlite(rusqlite::Error::QueryReturnedNoRows) => {
            "Không tìm thấy mục tiêu".to_string()
        }
        DbError::Sqlite(e) => format!("Lỗi cơ sở dữ liệu: {e}"),
        DbError::Io(e) => format!("Lỗi đọc/ghi file: {e}"),
        DbError::Logic(msg) => msg,
    }
}
