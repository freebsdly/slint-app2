use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample};
use hound::{WavSpec, WavWriter};
use log::{error, info, warn};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// 音频录制器
pub struct VoiceRecorder {
    stream: Option<cpal::Stream>,
    writer: Arc<Mutex<Option<WavWriter<BufWriter<File>>>>>,
    is_recording: bool,
}

impl VoiceRecorder {
    /// 创建新的音频录制器实例
    pub fn new() -> Self {
        Self {
            stream: None,
            writer: Arc::new(Mutex::new(None)),
            is_recording: false,
        }
    }

    /// 开始录音
    pub fn start_recording<P: AsRef<Path>>(
        &mut self,
        filename: P,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.is_recording {
            return Err("Already recording".into());
        }

        // 初始化音频设备
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or("Failed to get default input device")?;

        // 尝试获取默认配置，如果失败则尝试手动构建配置
        match device.default_input_config() {
            Ok(config) => {
                info!("Using default input config: {:?}", config);
                let sample_format = config.sample_format();
                let stream_config: cpal::StreamConfig = config.into();
                self.start_with_config(&device, &stream_config, sample_format, filename)
            }
            Err(e) => {
                error!("Failed to get default input config: {}", e);
                // 尝试手动构建一个安全的配置
                self.start_recording_safe(&device, filename)
            }
        }
    }

    /// 使用特定配置开始录音
    fn start_with_config<P: AsRef<Path>>(
        &mut self,
        device: &cpal::Device,
        config: &cpal::StreamConfig,
        sample_format: cpal::SampleFormat,
        filename: P,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // 创建WAV写入器
        let spec = WavSpec {
            channels: config.channels,         // 使用设备支持的声道数
            sample_rate: config.sample_rate.0, // 使用设备支持的采样率
            bits_per_sample: 16,               // 16位
            sample_format: hound::SampleFormat::Int,
        };

        // 确保目录存在
        if let Some(parent) = filename.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }

        let file = File::create(filename)?;
        let buffer = BufWriter::new(file);
        let wav_writer = WavWriter::new(buffer, spec)?;

        {
            let mut writer = self.writer.lock().unwrap();
            *writer = Some(wav_writer);
        }

        let channels = config.channels;
        let sample_rate = config.sample_rate.0;

        // 根据样本格式启动相应的录音流
        match sample_format {
            cpal::SampleFormat::I8 => self.start_stream::<i8>(device, config, sample_format)?,
            cpal::SampleFormat::I16 => self.start_stream::<i16>(device, config, sample_format)?,
            cpal::SampleFormat::I32 => self.start_stream::<i32>(device, config, sample_format)?,
            cpal::SampleFormat::F32 => self.start_stream_f32(device, config)?,
            format => return Err(format!("Unsupported sample format: {}", format).into()),
        }

        self.is_recording = true;
        info!(
            "Started recording with {} channels at {} Hz",
            channels, sample_rate
        );
        Ok(())
    }

    /// 使用安全配置开始录音
    fn start_recording_safe<P: AsRef<Path>>(
        &mut self,
        device: &cpal::Device,
        filename: P,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // 获取设备支持的配置范围
        let supported_configs = match device.supported_input_configs() {
            Ok(configs) => configs.collect::<Vec<_>>(),
            Err(e) => {
                error!("无法获取支持的输入配置: {}", e);
                return Err(format!("无法获取支持的输入配置: {}", e).into());
            }
        };

        if supported_configs.is_empty() {
            error!("设备不支持任何输入配置");
            return Err("设备不支持任何输入配置".into());
        }

        info!("支持的配置: {:?}", supported_configs);

        // 尝试几种常见的配置
        let supported_configs_copy = supported_configs.clone();

        // 首先尝试逐一使用支持的配置
        for supported_config in &supported_configs {
            info!("尝试支持的配置范围: {:?}", supported_config);

            // 尝试最大采样率
            let config = supported_config.with_max_sample_rate();
            info!("尝试使用最大采样率的配置: {:?}", config);
            let sample_format = supported_config.sample_format();
            let stream_config: cpal::StreamConfig = config.into();
            if let Ok(()) =
                self.try_config(device, filename.as_ref(), &stream_config, sample_format)
            {
                return Ok(());
            }
        }

        // 尝试各种支持的配置
        for supported_config in supported_configs_copy {
            // 尝试44100Hz（常见标准采样率）
            if let Some(config) = supported_config.try_with_sample_rate(cpal::SampleRate(44100)) {
                info!("尝试使用44100Hz采样率的配置: {:?}", config);
                let sample_format = supported_config.sample_format();
                let stream_config: cpal::StreamConfig = config.into();
                if let Ok(()) =
                    self.try_config(device, filename.as_ref(), &stream_config, sample_format)
                {
                    return Ok(());
                }
            }

            // 尝试48000Hz（另一个常见标准采样率）
            if let Some(config) = supported_config.try_with_sample_rate(cpal::SampleRate(48000)) {
                info!("尝试使用48000Hz采样率的配置: {:?}", config);
                let sample_format = supported_config.sample_format();
                let stream_config: cpal::StreamConfig = config.into();
                if let Ok(()) =
                    self.try_config(device, filename.as_ref(), &stream_config, sample_format)
                {
                    return Ok(());
                }
            }

            // 尝试最小采样率
            let config = supported_config.with_sample_rate(supported_config.min_sample_rate());
            info!("尝试使用最小采样率的配置: {:?}", config);
            let sample_format = supported_config.sample_format();
            let stream_config: cpal::StreamConfig = config.into();
            if let Ok(()) =
                self.try_config(device, filename.as_ref(), &stream_config, sample_format)
            {
                return Ok(());
            }
        }

        // 尝试构建一个最简单的配置（单声道，最低采样率）
        info!("尝试使用最简配置作为最后手段");
        if !supported_configs.is_empty() {
            if let Some(supported_config) = supported_configs.first() {
                let min_rate = supported_config.min_sample_rate();
                if let Some(config) = supported_config.try_with_sample_rate(min_rate) {
                    // 强制设置为单声道
                    let mut stream_config: cpal::StreamConfig = config.into();
                    stream_config.channels = 1;

                    if let Ok(()) = self.try_config(
                        device,
                        filename.as_ref(),
                        &stream_config,
                        supported_config.sample_format(),
                    ) {
                        return Ok(());
                    }
                }
            }
        }

        // 如果所有配置都失败了，尝试收集错误信息
        let mut last_error = None;

        // 再次尝试逐一使用支持的配置并收集错误
        for supported_config in &supported_configs {
            info!(
                "再次尝试支持的配置范围以收集错误信息: {:?}",
                supported_config
            );

            // 尝试最大采样率
            let config = supported_config.with_max_sample_rate();
            info!("尝试使用最大采样率的配置: {:?}", config);
            let sample_format = supported_config.sample_format();
            let stream_config: cpal::StreamConfig = config.into();
            match self.try_config(device, filename.as_ref(), &stream_config, sample_format) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    warn!("最大采样率配置失败: {}", e);
                    last_error = Some(e);
                }
            }
        }

        // 如果所有配置都失败了，返回最后一个错误
        let final_error = last_error.unwrap_or_else(|| "所有配置尝试均失败".into());
        error!("所有音频配置尝试均失败。最后一个错误: {}", final_error);
        Err(final_error.into())
    }

    /// 尝试使用特定配置进行录音
    fn try_config(
        &mut self,
        device: &cpal::Device,
        filename: &Path,
        config: &cpal::StreamConfig,
        sample_format: cpal::SampleFormat,
    ) -> Result<(), Box<dyn std::error::Error>> {
        info!("尝试使用配置: {:?}", config);

        // 创建WAV写入器
        let spec = WavSpec {
            channels: config.channels,
            sample_rate: config.sample_rate.0,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        // 确保目录存在
        if let Some(parent) = filename.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                error!("无法创建目录 {}: {}", parent.display(), e);
                return Err(format!("无法创建目录 {}: {}", parent.display(), e).into());
            }
        }

        let file = match File::create(filename) {
            Ok(file) => file,
            Err(e) => {
                error!("无法创建文件 {}: {}", filename.display(), e);
                return Err(format!("无法创建文件 {}: {}", filename.display(), e).into());
            }
        };

        let buffer = BufWriter::new(file);
        let wav_writer = match WavWriter::new(buffer, spec) {
            Ok(writer) => writer,
            Err(e) => {
                error!("无法创建WAV写入器: {}", e);
                return Err(format!("无法创建WAV写入器: {}", e).into());
            }
        };

        {
            let mut writer = self.writer.lock().unwrap();
            *writer = Some(wav_writer);
        }

        // 根据样本格式启动相应的录音流
        match sample_format {
            cpal::SampleFormat::I8 => self.start_stream::<i8>(device, config, sample_format)?,
            cpal::SampleFormat::I16 => self.start_stream::<i16>(device, config, sample_format)?,
            cpal::SampleFormat::I32 => self.start_stream::<i32>(device, config, sample_format)?,
            cpal::SampleFormat::F32 => self.start_stream_f32(device, config)?,
            format => {
                let err_msg = format!("不支持的样本格式: {:?}", format);
                error!("{}", err_msg);
                return Err(err_msg.into());
            }
        }

        self.is_recording = true;
        info!(
            "开始录音，通道数: {}，采样率: {} Hz",
            config.channels, config.sample_rate.0
        );
        Ok(())
    }

    /// 停止录音
    pub fn stop_recording(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.is_recording {
            warn!("录音器未在录音状态");
            return Err("录音器未在录音状态".into());
        }

        if let Some(stream) = self.stream.take() {
            drop(stream);
        }

        {
            let mut writer = self.writer.lock().unwrap();
            if let Some(wav_writer) = writer.take() {
                if let Err(e) = wav_writer.finalize() {
                    error!("无法完成WAV文件: {}", e);
                    return Err(format!("无法完成WAV文件: {}", e).into());
                }
            }
        }

        self.is_recording = false;
        info!("录音已停止");
        Ok(())
    }

    /// 检查是否正在录音
    pub fn is_recording(&self) -> bool {
        self.is_recording
    }

    /// 启动音频流
    fn start_stream<F>(
        &mut self,
        device: &cpal::Device,
        config: &cpal::StreamConfig,
        sample_format: cpal::SampleFormat,
    ) -> Result<(), Box<dyn std::error::Error>>
    where
        F: SizedSample + FromSample<f32>,
        f32: FromSample<F>,
    {
        let writer = self.writer.clone();
        let channels = config.channels;
        let sample_rate = config.sample_rate.0;

        // 改进错误处理，提供更详细的错误信息
        let err_fn = move |err| {
            error!(
                "音频流发生错误: {} (格式: {:?}, 通道数: {}, 采样率: {})",
                err, sample_format, channels, sample_rate
            );
        };

        // 尝试不同的缓冲区大小，以解决可能的后端问题
        let stream = device
            .build_input_stream(
                config,
                move |data: &[F], _: &cpal::InputCallbackInfo| {
                    write_data_from_sample::<F>(data, &writer).unwrap_or_else(|err| {
                        error!("写入音频数据时出错: {}", err);
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| {
                let err_msg = format!(
                    "无法构建输入流: {} (格式: {:?}, 通道数: {}, 采样率: {})",
                    e, sample_format, channels, sample_rate
                );
                error!("{}", err_msg);
                err_msg
            })?;

        stream.play().map_err(|e| {
            let err_msg = format!(
                "无法启动音频流播放: {} (格式: {:?}, 通道数: {}, 采样率: {})",
                e, sample_format, channels, sample_rate
            );
            error!("{}", err_msg);
            err_msg
        })?;
        self.stream = Some(stream);
        Ok(())
    }

    /// 启动音频流（专门用于F32格式）
    fn start_stream_f32(
        &mut self,
        device: &cpal::Device,
        config: &cpal::StreamConfig,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let writer = self.writer.clone();
        let channels = config.channels;
        let sample_rate = config.sample_rate.0;

        // 改进错误处理，提供更详细的错误信息
        let err_fn = move |err| {
            error!(
                "F32音频流发生错误: {} (通道数: {}, 采样率: {})",
                err, channels, sample_rate
            );
        };

        // 尝试不同的缓冲区大小，以解决可能的后端问题
        let stream = device
            .build_input_stream(
                config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    write_data_f32(data, &writer).unwrap_or_else(|err| {
                        error!("写入F32音频数据时出错: {}", err);
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| {
                let err_msg = format!(
                    "无法构建F32输入流: {} (通道数: {}, 采样率: {})",
                    e, channels, sample_rate
                );
                error!("{}", err_msg);
                err_msg
            })?;

        stream.play().map_err(|e| {
            let err_msg = format!(
                "无法启动F32音频流播放: {} (通道数: {}, 采样率: {})",
                e, channels, sample_rate
            );
            error!("{}", err_msg);
            err_msg
        })?;
        self.stream = Some(stream);
        Ok(())
    }
}

/// 将音频数据写入文件（适用于FromSample<f32>类型）
fn write_data_from_sample<T>(
    input: &[T],
    writer: &Arc<Mutex<Option<WavWriter<BufWriter<File>>>>>,
) -> Result<(), Box<dyn std::error::Error>>
where
    T: SizedSample + FromSample<f32>,
    f32: FromSample<T>,
{
    let mut guard = writer.lock().unwrap();
    if let Some(writer) = guard.as_mut() {
        for &sample in input.iter() {
            let f32_sample = f32::from_sample(sample);
            // 将f32样本转换为i16样本以匹配WAV规范
            let i16_sample = (f32_sample * i16::MAX as f32) as i16;
            if let Err(e) = writer.write_sample(i16_sample) {
                return Err(format!("写入音频样本失败: {}", e).into());
            }
        }
    }
    Ok(())
}

/// 将音频数据写入文件（适用于f32类型）
fn write_data_f32(
    input: &[f32],
    writer: &Arc<Mutex<Option<WavWriter<BufWriter<File>>>>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut guard = writer.lock().unwrap();
    if let Some(writer) = guard.as_mut() {
        for &sample in input.iter() {
            // 将f32样本转换为i16样本以匹配WAV规范
            let i16_sample = (sample * i16::MAX as f32) as i16;
            if let Err(e) = writer.write_sample(i16_sample) {
                return Err(format!("写入F32音频样本失败: {}", e).into());
            }
        }
    }
    Ok(())
}

impl Default for VoiceRecorder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use super::*;

    #[test]
    fn test_write_data_from_sample() {
        // 创建临时文件
        let test_file = "test_write_data.wav";
        let spec = WavSpec {
            channels: 1,
            sample_rate: 44100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        let file = File::create(test_file).unwrap();
        let buffer = BufWriter::new(file);
        let writer = WavWriter::new(buffer, spec).unwrap();
        let writer_arc = Arc::new(Mutex::new(Some(writer)));

        // 测试数据
        let test_data: Vec<i16> = vec![100, 200, 300, 400, 500];

        // 调用函数
        assert!(write_data_from_sample(&test_data, &writer_arc).is_ok());

        // 完成写入
        let mut guard = writer_arc.lock().unwrap();
        let writer = guard.take().unwrap();
        writer.finalize().unwrap();
        drop(guard);

        // 检查文件是否存在
        assert!(Path::new(test_file).exists());
        // 检查文件大小
        let metadata = std::fs::metadata(test_file).unwrap();
        assert!(metadata.len() > 0);

        // 清理测试文件
        std::fs::remove_file(test_file).unwrap();
    }

    #[test]
    fn test_write_data_f32() {
        // 创建临时文件
        let test_file = "test_write_data_f32.wav";
        let spec = WavSpec {
            channels: 1,
            sample_rate: 44100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        let file = File::create(test_file).unwrap();
        let buffer = BufWriter::new(file);
        let writer = WavWriter::new(buffer, spec).unwrap();
        let writer_arc = Arc::new(Mutex::new(Some(writer)));

        // 测试数据
        let test_data: Vec<f32> = vec![0.1, 0.2, 0.3, 0.4, 0.5];

        // 调用函数
        assert!(write_data_f32(&test_data, &writer_arc).is_ok());

        // 完成写入
        let mut guard = writer_arc.lock().unwrap();
        let writer = guard.take().unwrap();
        writer.finalize().unwrap();
        drop(guard);

        // 检查文件是否存在
        assert!(Path::new(test_file).exists());
        // 检查文件大小
        let metadata = std::fs::metadata(test_file).unwrap();
        assert!(metadata.len() > 0);

        // 清理测试文件
        std::fs::remove_file(test_file).unwrap();
    }
}
