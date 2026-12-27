"""Make a silent MP4 from the frames that `il_teatrino.cut.export` wrote. Needs ffmpeg and ffprobe.

python3 -m tools.rendering.encode FOLDER OUT.mp4 [--height 720]        One cut
python3 -m tools.rendering.encode TIMELINE.otio OUT.mp4 [--height 720]  All cuts of a timeline from `il_teatrino.cut.export_otio`

It checks every frame first. It refuses a folder that is not complete, and a video that exists.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from urllib.parse import unquote, urlsplit
from urllib.request import url2pathname


def read(folder):
    """What the export wrote about its frames, if all of them are there and unchanged."""
    folder = Path(folder)
    if folder.name.endswith('.partial') or not (folder/'sequence.json').is_file():
        raise ValueError(f'{folder} is not a complete export')
    sequence = json.loads((folder/'sequence.json').read_text())
    first, last = sequence['from'], sequence['to']
    if [f['frame'] for f in sequence['frames']] != list(range(first, last+1)):
        raise ValueError(f'{folder} does not have every frame from {first} to {last}')
    for frame in sequence['frames']:
        path = folder/f"{frame['frame']:04}.png"
        if frame['file'] != path.name:
            raise ValueError(f"{folder} has {frame['file']} in place of {path.name}")
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != frame['sha256']:
            raise ValueError(f'{path} is missing or has changed')
    return sequence


def film(timeline):
    """The clips of a timeline from `il_teatrino.cut.export_otio`: folder, sequence and frames of each."""
    timeline = Path(timeline)
    track, = json.loads(timeline.read_text())['tracks']['children']
    clips = []
    for clip in track['children']:
        name, media = clip.get('name'), clip.get('media_references', {}).get(clip.get('active_media_reference_key'), {})
        if clip['OTIO_SCHEMA'] != 'Clip.2' or media['OTIO_SCHEMA'] != 'ImageSequenceReference.1':
            raise ValueError(f'{name} has no exported frames. Export them, and then the timeline again')
        url = media['target_url_base']
        folder = Path(url2pathname(urlsplit(url).path)) if url.startswith('file:') else timeline.parent/unquote(url)
        sequence, part = read(folder), clip['source_range']
        first, count = int(part['start_time']['value']), int(part['duration']['value'])
        frames = sequence['frames'][first:first+count]
        if part['duration']['rate'] != sequence['fps'] or len(frames) != count:
            raise ValueError(f'{name} needs {count} frames from {first} on, which {folder} does not have')
        clips.append((folder, sequence, frames))
    return clips


def pictures(clips):
    """The frames as they were checked, whatever happens to the files meanwhile."""
    for folder, _, frames in clips:
        for frame in frames:
            data = (folder/frame['file']).read_bytes()
            if hashlib.sha256(data).hexdigest() != frame['sha256']:
                raise ValueError(f"{folder/frame['file']} has changed")
            yield data


def encode(source, out, height=None):
    """Make a video of one export, or of all cuts of a timeline."""
    source, out = Path(source).absolute(), Path(out).absolute()
    if source.suffix == '.otio':
        clips = film(source)
    else:
        sequence = read(source)
        clips = [(source, sequence, sequence['frames'])]
    count = sum(len(frames) for *_, frames in clips)
    if len(looks := {(s['fps'], s.get('width'), s.get('height')) for _, s, _ in clips}) != 1:
        raise ValueError(f'the frames must have one size and speed, and not {sorted(looks) or "no frames at all"}')
    (fps, *_), = looks
    if out.exists():
        raise FileExistsError(f'{out} exists')
    if height is not None and height < 2:
        raise ValueError('the height must be 2 or more')
    if out.suffix != '.mp4':
        raise ValueError('the video must end in .mp4')
    out.parent.mkdir(parents=True, exist_ok=True)
    # H.264 needs even sides, and players expect the colours of HD video.
    size = f'-2:{height//2*2}' if height else 'trunc(iw/2)*2:trunc(ih/2)*2'
    look = f'scale={size}:flags=lanczos:out_color_matrix=bt709:out_range=tv,format=yuv420p'
    colours = ['-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv']
    # A video that stops halfway does not get the name of a finished one.
    with tempfile.TemporaryDirectory(dir=out.parent, prefix='.encode-') as work:
        part = Path(work)/'video.mp4'
        command = ['ffmpeg', '-v', 'error', '-f', 'image2pipe', '-c:v', 'png', '-framerate', f'{fps:g}', '-i', '-', '-vf', look,
                   '-c:v', 'libx264', '-crf', '16', '-preset', 'slow', *colours, '-an', '-movflags', '+faststart', str(part)]
        maker = subprocess.Popen(command, stdin=subprocess.PIPE)
        try:
            with maker.stdin as pipe:
                for picture in pictures(clips):
                    pipe.write(picture)
        except BrokenPipeError:
            # It says itself what is wrong.
            pass
        except BaseException:
            maker.kill()
            maker.wait()
            raise
        if maker.wait():
            raise subprocess.CalledProcessError(maker.returncode, 'ffmpeg')
        probe = ['ffprobe', '-v', 'error', '-count_frames', '-show_entries', 'stream=codec_type,nb_read_frames,width,height,avg_frame_rate', '-of', 'json', str(part)]
        streams = json.loads(subprocess.run(probe, check=True, capture_output=True, text=True).stdout)['streams']
        if [s['codec_type'] for s in streams] != ['video'] or int(streams[0]['nb_read_frames']) != count:
            raise RuntimeError(f'the video does not have the {count} frames of the export: {streams}')
        # Unlike a rename, a link never takes the place of a file that came meanwhile.
        try:
            os.link(part, out)
        except FileExistsError:
            raise
        except OSError:
            # Some drives have no links. This refuses a file that exists, too.
            file = out.open('xb')
            try:
                # The last part can fail when the file is closed.
                with file as whole, part.open('rb') as made:
                    shutil.copyfileobj(made, whole)
            except BaseException:
                # It is ours, and not whole.
                out.unlink()
                raise
    return streams[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('source', type=Path, metavar='FOLDER', help='a complete export, or a timeline that ends in .otio')
    parser.add_argument('out', type=Path)
    parser.add_argument('--height', type=int, help='height of the video in pixels. That of the frames if omitted')
    args = parser.parse_args()
    try:
        made = encode(args.source, args.out, args.height)
    except (ValueError, KeyError, OSError, RuntimeError, subprocess.CalledProcessError) as e:
        raise SystemExit(str(e))
    print(f"{args.out}: {made['nb_read_frames']} frames, {made['width']}x{made['height']}")


if __name__ == '__main__':
    main()
