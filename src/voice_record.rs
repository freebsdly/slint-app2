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

impl VoiceRecorder
{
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
        let config = device.default_input_config()?;

        // 创建WAV写入器
        let spec = WavSpec {
            channels: 1,         // 单声道
            sample_rate: 44100,  // 44.1kHz采样率
            bits_per_sample: 16, // 16位
            sample_format: hound::SampleFormat::Int,
        };

        let file = File::create(filename)?;
        let buffer = BufWriter::new(file);
        let wav_writer = WavWriter::new(buffer, spec)?;

        {
            let mut writer = self.writer.lock().unwrap();
            *writer = Some(wav_writer);
        }

        // 根据样本格式启动相应的录音流
        match config.sample_format() {
            cpal::SampleFormat::I8 => self.start_stream::<i8>(&device, &config.into())?,
            cpal::SampleFormat::I16 => self.start_stream::<i16>(&device, &config.into())?,
            cpal::SampleFormat::I32 => self.start_stream::<i32>(&device, &config.into())?,
            cpal::SampleFormat::F32 => self.start_stream::<f32>(&device, &config.into())?,
            format => return Err(format!("Unsupported sample format: {}", format).into()),
        }

        self.is_recording = true;
        info!("Started recording");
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

        let err_fn = |err| {
            error!("An error occurred on stream: {}", err);
        };

        let stream = device.build_input_stream(
            config,
            move |data: &[F], _: &cpal::InputCallbackInfo| {
                write_data_from_sample::<F>(data, &writer).unwrap_or_else(|err| {
                    error!("Error writing audio data: {}", err);
                });
            },
            err_fn,
            None,
        )?;

        stream.play()?;
        self.stream = Some(stream);
        Ok(())
    }
}

/// 将音频数据写入文件
// fn write_data<T>(
//     input: &[T],
//     writer: &Arc<Mutex<Option<WavWriter<BufWriter<File>>>>>,
// ) -> Result<(), Box<dyn std::error::Error>>
// where
//     T: Sample + Into<f32>,
// {
//     let mut guard = writer.lock().unwrap();
//     if let Some(writer) = guard.as_mut() {
//         for &sample in input.iter() {
//             writer.write_sample(sample.into())?;
//         }
//         writer.flush()?;
//     }
//     Ok(())
// }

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
        writer.flush()?;
    }
    Ok(())
}

impl Default for VoiceRecorder {
    fn default() -> Self {
        Self::new()
    }
}
