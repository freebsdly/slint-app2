#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use crate::voice_record::VoiceRecorder; // 修正导入路径
    use std::path::Path;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_voice_recorder_creation() {
        let recorder = VoiceRecorder::new();
        assert!(!recorder.is_recording());
    }

    #[test]
    fn test_start_recording() {
        let mut recorder = VoiceRecorder::new();
        let test_file = "test_recording.wav";

        // 尝试开始录音
        match recorder.start_recording(test_file) {
            Ok(_) => {
                assert!(recorder.is_recording());
                // 停止录音
                assert!(recorder.stop_recording().is_ok());
                // 检查文件是否存在
                assert!(Path::new(test_file).exists());
                // 删除测试文件
                let _ = std::fs::remove_file(test_file);
            }
            Err(e) => {
                // 在某些环境中可能无法访问音频设备，这种情况下我们跳过测试
                println!("无法测试录音功能: {}", e);
            }
        }
    }

    #[test]
    fn test_stop_recording() {
        let mut recorder = VoiceRecorder::new();
        let test_file = "test_recording_stop.wav";

        match recorder.start_recording(test_file) {
            Ok(_) => {
                assert!(recorder.is_recording());
                assert!(recorder.stop_recording().is_ok());
                assert!(!recorder.is_recording());
                // 检查文件是否存在
                assert!(Path::new(test_file).exists());
                // 删除测试文件
                let _ = std::fs::remove_file(test_file);
            }
            Err(e) => {
                // 在某些环境中可能无法访问音频设备，这种情况下我们跳过测试
                println!("无法测试录音功能: {}", e);
            }
        }
    }

    #[test]
    fn test_double_start_recording() {
        let mut recorder = VoiceRecorder::new();
        let test_file1 = "test_recording_double1.wav";
        let test_file2 = "test_recording_double2.wav";

        match recorder.start_recording(test_file1) {
            Ok(_) => {
                // 尝试再次开始录音应该失败
                assert!(recorder.start_recording(test_file2).is_err());
                // 停止录音
                assert!(recorder.stop_recording().is_ok());
                // 检查第一个文件是否存在
                assert!(Path::new(test_file1).exists());
                // 确保第二个文件不存在
                assert!(!Path::new(test_file2).exists());
                // 删除测试文件
                let _ = std::fs::remove_file(test_file1);
            }
            Err(e) => {
                // 在某些环境中可能无法访问音频设备，这种情况下我们跳过测试
                println!("无法测试录音功能: {}", e);
            }
        }
    }

    #[test]
    fn test_double_stop_recording() {
        let mut recorder = VoiceRecorder::new();
        let test_file = "test_recording_double_stop.wav";

        match recorder.start_recording(test_file) {
            Ok(_) => {
                // 停止录音
                assert!(recorder.stop_recording().is_ok());
                // 再次停止应该失败
                assert!(recorder.stop_recording().is_err());
                // 检查文件是否存在
                assert!(Path::new(test_file).exists());
                // 删除测试文件
                let _ = std::fs::remove_file(test_file);
            }
            Err(e) => {
                // 在某些环境中可能无法访问音频设备，这种情况下我们跳过测试
                println!("无法测试录音功能: {}", e);
            }
        }
    }

    #[test]
    fn test_recording_with_duration() {
        let mut recorder = VoiceRecorder::new();
        let test_file = "test_recording_duration.wav";

        match recorder.start_recording(test_file) {
            Ok(_) => {
                assert!(recorder.is_recording());
                // 录音一段时间
                thread::sleep(Duration::from_secs(2));
                assert!(recorder.stop_recording().is_ok());
                assert!(!recorder.is_recording());
                // 检查文件是否存在
                assert!(Path::new(test_file).exists());
                // 检查文件大小应该大于0
                if let Ok(metadata) = std::fs::metadata(test_file) {
                    assert!(metadata.len() > 0);
                }
                // 删除测试文件
                let _ = std::fs::remove_file(test_file);
            }
            Err(e) => {
                // 在某些环境中可能无法访问音频设备，这种情况下我们跳过测试
                println!("无法测试录音功能: {}", e);
            }
        }
    }
}
