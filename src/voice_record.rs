use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample};
use hound::{WavSpec, WavWriter};
use log::{error, info};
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
        let config = match device.default_input_config() {
            Ok(config) => {
                info!("Using default input config: {:?}", config);
                config
            }
            Err(e) => {
                error!("Failed to get default input config: {}", e);
                // 尝试手动构建一个安全的配置
                return self.start_recording_safe(&device, filename);
            }
        };

        // 创建WAV写入器
        let spec = WavSpec {
            channels: config.channels(),         // 使用设备支持的声道数
            sample_rate: config.sample_rate().0, // 使用设备支持的采样率
            bits_per_sample: 16,                 // 16位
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

        let channels = config.channels();
        let sample_rate = config.sample_rate().0;
        // 根据样本格式启动相应的录音流
        match config.sample_format() {
            cpal::SampleFormat::I8 => self.start_stream::<i8>(&device, &config.into())?,
            cpal::SampleFormat::I16 => self.start_stream::<i16>(&device, &config.into())?,
            cpal::SampleFormat::I32 => self.start_stream::<i32>(&device, &config.into())?,
            cpal::SampleFormat::F32 => self.start_stream::<f32>(&device, &config.into())?,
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
            Err(e) => return Err(format!("Failed to get supported input configs: {}", e).into()),
        };

        if supported_configs.is_empty() {
            return Err("No supported input configs found".into());
        }

        info!("Supported configs: {:?}", supported_configs);

        // 尝试几种常见的配置
        let mut last_error = None;

        // 尝试使用默认配置
        if let Ok(config) = device.default_input_config() {
            info!("Trying default config: {:?}", config);
            let sample_format = config.sample_format();
            match self.try_config(device, filename.as_ref(), &config.into(), sample_format) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    error!("Default config failed: {}", e);
                    last_error = Some(e);
                }
            }
        }

        // 尝试各种支持的配置
        for supported_config in supported_configs {
            // 尝试最大采样率
            let config = supported_config.with_max_sample_rate();
            info!("Trying config with max sample rate: {:?}", config);
            let sample_format = supported_config.sample_format();
            match self.try_config(device, filename.as_ref(), &config.into(), sample_format) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    error!("Max sample rate config failed: {}", e);
                    last_error = Some(e);
                }
            }

            // 尝试44100Hz（常见标准采样率）
            if let Some(config) = supported_config.try_with_sample_rate(cpal::SampleRate(44100)) {
                info!("Trying config with 44100 Hz: {:?}", config);
                let sample_format = supported_config.sample_format();
                match self.try_config(device, filename.as_ref(), &config.into(), sample_format) {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        error!("44100 Hz config failed: {}", e);
                        last_error = Some(e);
                    }
                }
            }

            // 尝试48000Hz（另一个常见标准采样率）
            if let Some(config) = supported_config.try_with_sample_rate(cpal::SampleRate(48000)) {
                info!("Trying config with 48000 Hz: {:?}", config);
                let sample_format = supported_config.sample_format();
                match self.try_config(device, filename.as_ref(), &config.into(), sample_format) {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        error!("48000 Hz config failed: {}", e);
                        last_error = Some(e);
                    }
                }
            }

            // 尝试最小采样率
            let config = supported_config.with_sample_rate(supported_config.min_sample_rate());
            info!("Trying config with min sample rate: {:?}", config);
            let sample_format = supported_config.sample_format();
            match self.try_config(device, filename.as_ref(), &config.into(), sample_format) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    error!("Min sample rate config failed: {}", e);
                    last_error = Some(e);
                }
            }
        }

        // 如果所有配置都失败了，返回最后一个错误
        Err(last_error
            .unwrap_or_else(|| "All config attempts failed".into())
            .into())
    }

    /// 尝试使用特定配置进行录音
    fn try_config(
        &mut self,
        device: &cpal::Device,
        filename: &Path,
        config: &cpal::StreamConfig,
        sample_format: cpal::SampleFormat,
    ) -> Result<(), Box<dyn std::error::Error>> {
        info!("Attempting to use config: {:?}", config);

        // 创建WAV写入器
        let spec = WavSpec {
            channels: config.channels,
            sample_rate: config.sample_rate.0,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        // 确保目录存在
        if let Some(parent) = filename.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let file = File::create(filename)?;
        let buffer = BufWriter::new(file);
        let wav_writer = WavWriter::new(buffer, spec)?;

        {
            let mut writer = self.writer.lock().unwrap();
            *writer = Some(wav_writer);
        }

        // 根据样本格式启动相应的录音流
        match sample_format {
            cpal::SampleFormat::I8 => self.start_stream::<i8>(&device, config)?,
            cpal::SampleFormat::I16 => self.start_stream::<i16>(&device, config)?,
            cpal::SampleFormat::I32 => self.start_stream::<i32>(&device, config)?,
            cpal::SampleFormat::F32 => self.start_stream::<f32>(&device, config)?,
            format => return Err(format!("Unsupported sample format: {}", format).into()),
        }

        self.is_recording = true;
        info!(
            "Started recording with {} channels at {} Hz",
            config.channels, config.sample_rate.0
        );
        Ok(())
    }

    /// 停止录音
    pub fn stop_recording(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.is_recording {
            return Err("Not recording".into());
        }

        if let Some(stream) = self.stream.take() {
            drop(stream);
        }

        {
            let mut writer = self.writer.lock().unwrap();
            if let Some(wav_writer) = writer.take() {
                wav_writer.finalize()?;
            }
        }

        self.is_recording = false;
        info!("Stopped recording");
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
    ) -> Result<(), Box<dyn std::error::Error>>
    where
        F: SizedSample + FromSample<f32>,
        f32: FromSample<F>,
    {
        let writer = self.writer.clone();

        // 改进错误处理，提供更详细的错误信息
        let err_fn = |err| {
            error!("An error occurred on stream: {}", err);
        };

        // 尝试不同的缓冲区大小，以解决可能的后端问题
        let stream = device
            .build_input_stream(
                config,
                move |data: &[F], _: &cpal::InputCallbackInfo| {
                    write_data_from_sample::<F>(data, &writer).unwrap_or_else(|err| {
                        error!("Error writing audio data: {}", err);
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("Failed to build input stream: {}.\nConfig: {:?}", e, config))?;

        stream
            .play()
            .map_err(|e| format!("Failed to start stream playback: {}", e))?;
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
            writer.write_sample(f32_sample)?;
        }
        // 不要在这里flush，因为频繁的flush会影响性能
    }
    Ok(())
}

impl Default for VoiceRecorder {
    fn default() -> Self {
        Self::new()
    }
}
