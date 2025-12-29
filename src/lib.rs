use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use walkdir::WalkDir;

/// Detect if a file is a text file
pub fn is_text_file(path: &Path) -> bool {
    let mut file = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };

    let mut buffer = vec![0u8; 512];
    let bytes_read = match file.read(&mut buffer) {
        Ok(n) => n,
        Err(_) => return false,
    };

    if bytes_read == 0 {
        return true; // Empty files are considered text files
    }

    buffer.truncate(bytes_read);

    // Try to decode as UTF-8
    match String::from_utf8(buffer.clone()) {
        Ok(text) => {
            // Check if it contains too many control characters (excluding common text control characters)
            let control_chars = text.chars().filter(|c| {
                let code = *c as u32;
                // Exclude common text control characters: \n, \r, \t, and some Unicode control characters
                code < 32 && code != 9 && code != 10 && code != 13
            }).count();
            
            // If control characters exceed 5%, it might not be a plain text file
            control_chars * 100 / text.len().max(1) < 5
        }
        Err(_) => {
            // If not valid UTF-8, check if it might be other text encoding
            // Simple check: if most bytes are printable ASCII or common characters, it might be text
            let printable = buffer.iter().filter(|&&b| {
                (b >= 32 && b < 127) || b == 9 || b == 10 || b == 13
            }).count();
            
            printable * 100 / buffer.len().max(1) > 80
        }
    }
}

/// Process a single file
pub fn process_file(filepath: &Path) -> io::Result<()> {
    // Check if it's a text file
    if !is_text_file(filepath) {
        println!("Skipping non-text file: {}", filepath.display());
        return Ok(());
    }

    // Read file content
    let content = fs::read(filepath)?;

    // Create temporary file (in the same directory)
    let parent_dir = filepath.parent().unwrap_or(Path::new("."));
    let file_name = filepath.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "Cannot get filename")
    })?;
    
    // Create temporary filename: add .tmp after original filename
    let temp_path = parent_dir.join(format!("{}.tmp", file_name.to_string_lossy()));

    // Write content to temporary file
    {
        let mut temp_file = fs::File::create(&temp_path)?;
        temp_file.write_all(&content)?;
        temp_file.sync_all()?;
    }

    // Try to remove original file
    match fs::remove_file(filepath) {
        Ok(_) => {
            // Successfully removed, rename temporary file to original filename
            fs::rename(&temp_path, filepath)?;
            println!("Successfully rebuilt file: {}", filepath.display());
        }
        Err(e) => {
            // Failed to remove, delete temporary file and keep original file
            let _ = fs::remove_file(&temp_path);
            eprintln!("Warning: Cannot remove original file {}, original file preserved: {}", filepath.display(), e);
        }
    }

    Ok(())
}

/// Batch process directory
pub fn process_directory(dir: &Path, suffix: Option<&str>, recursive: bool) -> io::Result<()> {
    let mut processed_count = 0;
    let mut error_count = 0;

    if recursive {
        // Recursive processing
        for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() {
                // Check filename suffix
                if let Some(suffix) = suffix {
                    let file_name = path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    if !file_name.ends_with(suffix) {
                        continue;
                    }
                }

                match process_file(path) {
                    Ok(_) => processed_count += 1,
                    Err(e) => {
                        error_count += 1;
                        eprintln!("Failed to process file {}: {}", path.display(), e);
                    }
                }
            }
        }
    } else {
        // Only process current directory
        let entries = fs::read_dir(dir)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_file() {
                // Check filename suffix
                if let Some(suffix) = suffix {
                    let file_name = path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    if !file_name.ends_with(suffix) {
                        continue;
                    }
                }

                match process_file(&path) {
                    Ok(_) => processed_count += 1,
                    Err(e) => {
                        error_count += 1;
                        eprintln!("Failed to process file {}: {}", path.display(), e);
                    }
                }
            }
        }
    }

    println!("Processing completed: {} succeeded, {} failed", processed_count, error_count);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_is_text_file_with_utf8_text() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        
        fs::write(&file_path, "Hello, world!\nThis is a test file.").unwrap();
        
        assert!(is_text_file(&file_path));
    }

    #[test]
    fn test_is_text_file_with_empty_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("empty.txt");
        
        fs::File::create(&file_path).unwrap();
        
        assert!(is_text_file(&file_path));
    }

    #[test]
    fn test_is_text_file_with_binary_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("binary.bin");
        
        // Create a file with binary data (many null bytes and control characters)
        let binary_data = vec![0u8; 100];
        fs::write(&file_path, binary_data).unwrap();
        
        assert!(!is_text_file(&file_path));
    }

    #[test]
    fn test_is_text_file_with_non_utf8_text() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("latin1.txt");
        
        // Create a file with Latin-1 encoded text (valid text but not UTF-8)
        let latin1_data = b"Hello\xE9 world"; // é in Latin-1
        fs::write(&file_path, latin1_data).unwrap();
        
        // Should still be detected as text (mostly printable)
        assert!(is_text_file(&file_path));
    }

    #[test]
    fn test_process_file_success() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        let original_content = "Hello, world!\nThis is test content.";
        
        // Create original file
        fs::write(&file_path, original_content).unwrap();
        
        // Process the file
        let result = process_file(&file_path);
        assert!(result.is_ok());
        
        // Verify file still exists and content is preserved
        assert!(file_path.exists());
        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(content, original_content);
        
        // Verify temporary file doesn't exist
        let temp_path = temp_dir.path().join("test.txt.tmp");
        assert!(!temp_path.exists());
    }

    #[test]
    fn test_process_file_skips_non_text() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("binary.bin");
        
        // Create binary file
        let binary_data = vec![0u8, 1u8, 2u8, 255u8, 128u8];
        fs::write(&file_path, binary_data).unwrap();
        
        // Process should skip non-text files
        let result = process_file(&file_path);
        assert!(result.is_ok());
        
        // File should still exist (not processed)
        assert!(file_path.exists());
    }

    #[test]
    fn test_process_directory_with_suffix() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create files with different suffixes
        fs::write(temp_dir.path().join("file1.txt"), "content1").unwrap();
        fs::write(temp_dir.path().join("file2.txt"), "content2").unwrap();
        fs::write(temp_dir.path().join("file3.log"), "content3").unwrap();
        
        // Process only .txt files
        let result = process_directory(temp_dir.path(), Some(".txt"), false);
        assert!(result.is_ok());
        
        // All files should still exist
        assert!(temp_dir.path().join("file1.txt").exists());
        assert!(temp_dir.path().join("file2.txt").exists());
        assert!(temp_dir.path().join("file3.log").exists());
    }

    #[test]
    fn test_process_directory_without_suffix() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create text files
        fs::write(temp_dir.path().join("file1.txt"), "content1").unwrap();
        fs::write(temp_dir.path().join("file2.txt"), "content2").unwrap();
        
        // Process all text files
        let result = process_directory(temp_dir.path(), None, false);
        assert!(result.is_ok());
        
        // Files should still exist
        assert!(temp_dir.path().join("file1.txt").exists());
        assert!(temp_dir.path().join("file2.txt").exists());
    }

    #[test]
    fn test_process_directory_recursive() {
        let temp_dir = TempDir::new().unwrap();
        let sub_dir = temp_dir.path().join("subdir");
        fs::create_dir(&sub_dir).unwrap();
        
        // Create files in root and subdirectory
        fs::write(temp_dir.path().join("file1.txt"), "content1").unwrap();
        fs::write(sub_dir.join("file2.txt"), "content2").unwrap();
        
        // Process recursively
        let result = process_directory(temp_dir.path(), None, true);
        assert!(result.is_ok());
        
        // Both files should still exist
        assert!(temp_dir.path().join("file1.txt").exists());
        assert!(sub_dir.join("file2.txt").exists());
    }

    #[test]
    fn test_process_directory_non_recursive() {
        let temp_dir = TempDir::new().unwrap();
        let sub_dir = temp_dir.path().join("subdir");
        fs::create_dir(&sub_dir).unwrap();
        
        // Create files in root and subdirectory
        fs::write(temp_dir.path().join("file1.txt"), "content1").unwrap();
        fs::write(sub_dir.join("file2.txt"), "content2").unwrap();
        
        // Process non-recursively
        let result = process_directory(temp_dir.path(), None, false);
        assert!(result.is_ok());
        
        // Root file should exist, subdirectory file should also exist (not processed)
        assert!(temp_dir.path().join("file1.txt").exists());
        assert!(sub_dir.join("file2.txt").exists());
    }
}

