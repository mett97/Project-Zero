use rocket::http::Status;
use std::path::PathBuf;

#[options("/<_path..>", rank = 100)]
pub fn preflight(_path: PathBuf) -> Status {
    Status::NoContent
}
