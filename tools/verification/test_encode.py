"""The video tool refuses what is not a whole export, and leaves other files alone. Needs Pillow, ffmpeg and ffprobe.

python3 -m unittest tools.verification.test_encode
"""
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest import mock

from PIL import Image

from tools.rendering import encode


class Encode(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)
        self.folder = self.work/'shot-1'
        self.folder.mkdir()
        frames = []
        for i in range(3, 8):
            path = self.folder/f'{i:04}.png'
            Image.new('RGB', (65, 33), (i*30, 0, 0)).save(path)
            frames.append(dict(file=path.name, frame=i, sha256=hashlib.sha256(path.read_bytes()).hexdigest()))
        self.sequence = {'fps': 30., 'from': 3, 'to': 7, 'frames': frames}
        self.write()

    def write(self):
        (self.folder/'sequence.json').write_text(json.dumps(self.sequence))

    def test_a_whole_export_becomes_a_video(self):
        # Another video that only looks like a temporary file.
        other = self.work/'out.part.mp4'
        other.write_text('mine')
        made = encode.encode(self.folder, self.work/'out.mp4')
        self.assertEqual((made['nb_read_frames'], made['width'], made['height']), ('5', 64, 32))
        self.assertEqual(sorted(p.name for p in self.work.iterdir()), ['out.mp4', 'out.part.mp4', 'shot-1'])
        self.assertEqual(other.read_text(), 'mine')

    def test_a_video_that_comes_meanwhile_stays(self):
        out, run = self.work/'out.mp4', encode.subprocess.run

        def slow(*args, **more):
            out.write_text('mine')
            return run(*args, **more)
        with mock.patch.object(encode.subprocess, 'run', slow), self.assertRaises(FileExistsError):
            encode.encode(self.folder, out)
        self.assertEqual(out.read_text(), 'mine')
        out.unlink()
        # On a drive without links, it comes in the last moment.
        def link(*_):
            out.write_text('mine')
            raise PermissionError
        with mock.patch.object(encode.os, 'link', link), self.assertRaises(FileExistsError):
            encode.encode(self.folder, out)
        self.assertEqual(out.read_text(), 'mine')
        out.unlink()
        with mock.patch.object(encode.os, 'link', side_effect=PermissionError), mock.patch.object(encode.shutil, 'copyfileobj', side_effect=OSError('full')):
            with self.assertRaisesRegex(OSError, 'full'):
                encode.encode(self.folder, out)
        self.assertFalse(out.exists())
        with mock.patch.object(encode.os, 'link', side_effect=PermissionError):
            encode.encode(self.folder, out)
        self.assertGreater(out.stat().st_size, 500)

    def test_a_percent_sign_in_the_folder_is_only_a_name(self):
        # ffmpeg would read %% as %, and find other pictures there.
        folder, other = self.work/'shot%%', self.work/'shot%'
        self.folder = self.folder.rename(folder)
        other.mkdir()
        for i in range(3, 8):
            Image.new('RGB', (64, 32), (0, 255, 0)).save(other/f'{i:04}.png')
        encode.encode(folder, self.work/'out.mp4')
        encode.subprocess.run(['ffmpeg', '-v', 'error', '-i', self.work/'out.mp4', '-frames:v', '1', self.work/'first.png'], check=True)
        with Image.open(self.work/'first.png') as first:
            red, green, _ = first.convert('RGB').getpixel((30, 15))
        self.assertGreater(red, 60)
        self.assertLess(green, 40)

    def test_paths_can_be_relative(self):
        before = os.getcwd()
        self.addCleanup(os.chdir, before)
        os.chdir(self.work)
        encode.encode('shot-1', 'new/out.mp4')
        self.assertTrue((self.work/'new/out.mp4').is_file())

    def test_a_copy_that_fails_while_closing_leaves_nothing(self):
        out, real = self.work/'out.mp4', Path.open

        class Full:
            """The rest of the file only goes to the drive when it is closed."""
            def __init__(self, file):
                self.file = file

            def __enter__(self):
                return self.file

            def __exit__(self, *_):
                self.file.close()
                raise OSError('full')

        def opened(path, mode='r', *args, **more):
            file = real(path, mode, *args, **more)
            return Full(file) if mode == 'xb' else file
        with mock.patch.object(encode.os, 'link', side_effect=PermissionError), mock.patch.object(Path, 'open', opened):
            with self.assertRaisesRegex(OSError, 'full'):
                encode.encode(self.folder, out)
        self.assertFalse(out.exists())

    def test_what_is_not_whole_is_refused(self):
        def refused(words, **more):
            with self.assertRaisesRegex(ValueError, words):
                encode.encode(self.folder, self.work/'out.mp4', **more)
        refused('2 or more', height=0)
        frames = self.sequence['frames']
        # The checksum would fit, but ffmpeg reads the files by their numbers.
        a, b = frames[0], frames[1]
        self.sequence['frames'] = [{**b, 'frame': 3}, {**a, 'frame': 4}, *frames[2:]]
        self.write()
        refused('in place of 0003.png')
        self.sequence['frames'] = frames[:-1]
        self.write()
        refused('every frame from 3 to 7')
        self.sequence['frames'] = frames
        self.write()
        (self.folder/'0005.png').write_bytes(b'')
        refused('missing or has changed')
        self.folder = self.folder.rename(self.work/'shot-1.partial')
        refused('not a complete export')


if __name__ == '__main__':
    unittest.main()
