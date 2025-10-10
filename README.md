# Slint App with Audio Recording

This is a demo application showcasing how to integrate audio recording functionality in a Slint-based Android application written in Rust.

## Features

- UI built with Slint
- Audio recording capability using CPAL
- Android permission handling for microphone access
- Cross-platform design (though currently focused on Android)

## Android Setup

To build and run this application on Android, you'll need:

1. Android SDK
2. Android NDK
3. Rust with Android targets installed

### Permissions

The app requires the `RECORD_AUDIO` permission to function properly. This permission is:
- Declared in the AndroidManifest.xml
- Requested at app startup using JNI to call into Java code

The permission request is handled through the `PermissionHelper.java` class which checks and requests the necessary permissions.

## Building for Android

```bash
# Add Android targets
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android

# Install cargo-apk
cargo install cargo-apk

# Build and run
cargo apk run
```

## Project Structure

- `src/lib.rs`: Main entry point and UI logic
- `src/voice_record.rs`: Audio recording implementation
- `java/com/yourapp/PermissionHelper.java`: Android permission handling
- `ui/app-window.slint`: UI definition

## How It Works

On Android, the app follows these steps:

1. When the app starts, it initializes logging and checks for audio recording permissions
2. If permissions are not granted, it requests them through JNI calls to Java helper methods
3. The UI provides buttons to increase/decrease a counter and to start/stop recording
4. Audio is recorded using the CPAL library and saved as WAV files