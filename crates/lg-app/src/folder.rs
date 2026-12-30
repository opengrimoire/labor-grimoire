//! Folders that only the user can read.

use std::io;
use std::path::Path;

/// Creates a folder and closes it to other users. On Windows, the profile folder of the user already does that.
pub fn create_private(folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn other_users_cannot_read_the_folder() {
        let place = tempfile::tempdir().expect("a folder");
        let folder = place.path().join("a/b");
        create_private(&folder).expect("a private folder");
        create_private(&folder).expect("the same folder again");
        let mode = std::fs::metadata(&folder)
            .expect("the folder")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
