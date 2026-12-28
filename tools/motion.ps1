$ErrorActionPreference = 'Stop'
cargo run --locked --example motion --message-format short
if ($LASTEXITCODE -ne 0) { throw 'Preview build failed' }
ffmpeg -y -v error -f rawvideo -pixel_format rgba -video_size 776x648 -framerate 30 -i target/checks/indicators.rgba -filter_complex "[0:v]fps=25,scale=620:-2:flags=lanczos,split[a][b];[a]palettegen=max_colors=160[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" -loop 0 design/indicators.gif
if ($LASTEXITCODE -ne 0) { throw 'GIF encoding failed' }
