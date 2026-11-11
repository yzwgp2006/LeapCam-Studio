# FFmpeg Corresponding Source

SportCamera Receiver bundles unmodified FFmpeg 8.1 command-line executables
installed from the Homebrew `ffmpeg` formula for Apple Silicon macOS.

- FFmpeg source: https://ffmpeg.org/releases/ffmpeg-8.1.tar.xz
- Homebrew formula and build definition: https://github.com/Homebrew/homebrew-core/blob/HEAD/Formula/f/ffmpeg.rb
- Homebrew source repository: https://github.com/Homebrew/homebrew-core

The bundled executable reports its exact configure arguments through
`ffmpeg -version`. The adjacent `LICENSE.md` and `COPYING.*` files contain the
applicable FFmpeg license terms. Licenses copied from dynamically loaded
Homebrew dependencies are under `ffmpeg-dependencies/`.

Before public distribution, publish the exact corresponding FFmpeg and
Homebrew formula source beside the application download and complete a license
review for the selected external codecs.
