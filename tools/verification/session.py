"""Run the real editor in a throwaway profile, so no existing project, tab, key or extension is touched.

python3 -m tools.verification.session OUT     Make the profile for `hands`, `two_hands`, `hand_controls` and `acting`, without the Matrix scenes
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

from tools.paths import JACKDAW_HOME, REPO_ROOT, WORKSPACE
from tools.verification.mcp import Client

clock = time.perf_counter
# Software rendering is slow. Captures do not depend on the window, so checks that only capture use a small one.
SMALL = '1024x600'
EMPTY = '''// jackdaw 0.20.2 | bevy 0.20
#SceneRoot
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Visible
'''


def memory(pid):
    """Process RSS and the GPU memory the kernel attributes to it, without double counting duplicated handles. Anonymous memory is what the process allocated itself, file memory is mapped programs and assets."""
    proc = Path('/proc')/str(pid)
    fields = dict(line.split(':', 1) for line in (proc/'status').read_text().splitlines())
    shared, dedicated = {}, {}
    for f in (proc/'fdinfo').iterdir():
        try:
            data = dict(l.split(':', 1) for l in f.read_text().splitlines() if l.startswith('drm-'))
        except OSError:
            continue
        for key, clients in [('drm-resident-gtt', shared), ('drm-resident-vram0', dedicated)]:
            if key in data:
                n, *unit = data[key].split()
                clients[data['drm-client-id']] = int(n)*dict(KiB=1024, MiB=1048576, GiB=1073741824, B=1)[unit[0] if unit else 'B']
    total = lambda clients: sum(clients.values())/1048576 if clients else None
    mib = lambda key: int(fields[key].split()[0])/1024
    return dict(rss_mib=mib('VmRSS'), anonymous_mib=mib('RssAnon'), file_mib=mib('RssFile'), gtt_mib=total(shared), vram_mib=total(dedicated))


def environment(profile):
    """Every path the editor and its CLI write to lives inside the profile."""
    return dict(os.environ, PATH=f"{JACKDAW_HOME}:{os.environ['PATH']}", JACKDAW_CONFIG_DIR=str(profile/'config'), XDG_DATA_HOME=str(profile/'data'),
                PKG_CONFIG_PATH=os.environ.get('PKG_CONFIG_PATH', str(WORKSPACE/'pkgconfig')), JACKDAW_PIE_PREBUILD='0', JACKDAW_SKIP_INITIAL_BUILD='1',
                JACKDAW_SKIP_SETUP_CHECK='1', RUST_MIN_STACK='33554432', RUSTUP_TOOLCHAIN=(JACKDAW_HOME/'toolchain.txt').read_text().strip())


def create_profile(profile):
    """Make an empty project and a signing key that exists only here."""
    project = profile/'project'
    for folder in [profile/'config', profile/'data', project/'assets/scenes', project/'.jackdaw']:
        folder.mkdir(parents=True)
    (project/'jackdaw.toml').touch()
    install_extension(profile)
    return project


def install_extension(profile):
    """Pack and install the library that `jd build` left in the checkout, replacing an earlier one."""
    env = environment(profile)
    run = lambda *args: subprocess.run(['jd', 'extension', *args], cwd=REPO_ROOT, env=env, check=True, capture_output=True, text=True).stdout
    key = profile/'config/publisher-key.pk8'
    if not key.exists():
        run('keygen', str(key))
    packed = REPO_ROOT/re.search(r'\S+\.jdext', run('pack', '--key', str(key)))[0]
    bundle = packed.replace(profile/packed.name)
    run('verify', str(bundle))
    # `jd extension uninstall` keeps the version folder until the next editor start, and refuses the same version until then.
    shutil.rmtree(profile/'data/jackdaw/extensions', ignore_errors=True)
    run('install', str(bundle), '--trust-publisher')


class Session:
    def __init__(self, profile, scene, *, size='1920x1080', port=15740, log='editor.log', env=()):
        self.profile, self.project = profile, profile/'project'
        env = dict(environment(profile), JACKDAW_OPEN_PROJECT=str(self.project), JACKDAW_REMOTE_PORT=str(port), JACKDAW_WINDOW_SIZE=size, **dict(env))
        # The client starts `jd` from the inherited PATH.
        os.environ.update({k: env[k] for k in ('PATH', 'JACKDAW_CONFIG_DIR', 'XDG_DATA_HOME')})
        ready = self.project/'.jackdaw/editor.json'
        ready.unlink(missing_ok=True)
        (self.project/'.jackdaw/project.json').write_text(json.dumps(dict(name='project', description='', last_open_tabs=[f'assets/scenes/{scene}'], last_active_tab=0)))
        now = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
        (profile/'config/recent.json').write_text(json.dumps(dict(projects=[dict(path=str(self.project), name='project', last_opened=now)])))
        self.log = profile/log
        start = clock()
        with self.log.open('w') as out:
            self.proc = subprocess.Popen(['jackdaw'], cwd=profile, env=env, stdout=out, stderr=subprocess.STDOUT)
        try:
            while not ready.exists():
                if self.proc.poll() is not None:
                    raise RuntimeError(f'Editor exited, inspect {self.log}')
                if clock()-start > 60:
                    raise TimeoutError('editor startup')
                time.sleep(.1)
            time.sleep(1)
            self.client = Client(self.project)
        except BaseException:
            self.close()
            raise
        self.startup_ms = (clock()-start)*1000
        try:
            # The editor brings its start tab forward in one of its first frames, which are slow. A scene that was opened before that is behind it.
            self.client.call('wait', frames=30)
        except BaseException:
            self.close()
            raise

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def close(self):
        if hasattr(self, 'client'):
            self.client.close()
        self.proc.terminate()
        try:
            self.proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()

    def op(self, name, /, **params):
        return self.client.op(name, **params)

    def editor_op(self, name, /, *, history=False, **params):
        """Call one of Jackdaw's own operators."""
        response = self.client.call('call_operator', id=name, params=params, history=history)
        if 'finished' not in response.lower():
            raise RuntimeError(f'{name}: {response}')
        return response

    def wait_file(self, path, seconds):
        """Capture and probe files appear by rename, so an existing file is complete."""
        deadline = clock()+seconds
        while not path.exists():
            if self.proc.poll() is not None:
                raise RuntimeError(f'Editor exited, inspect {self.log}')
            if clock() > deadline:
                raise TimeoutError(path)
            time.sleep(.005)

    def measure(self, frames=1, warmup=0, advance=False):
        path = self.profile/'probe.json'
        path.unlink(missing_ok=True)
        self.op('performance.sample', path=str(path), frames=frames, warmup=warmup, advance=advance)
        self.wait_file(path, max(30, frames+warmup))
        return json.loads(path.read_text())

    def open(self, scene, cut, actors, seconds=45):
        """Open a document and wait until every animated actor of the cut is bound. Returns the load time in ms."""
        start = clock()
        self.client.call('open_scene', path=f'scenes/{scene}')
        while True:
            try:
                self.op('cut.apply', name=cut, t=0.)
                state = self.measure()
                if state['cut'] == cut and state['bound'] == actors and (not actors or state['visible_skinned_primitives']):
                    return (clock()-start)*1000
            except RuntimeError:
                if self.proc.poll() is not None:
                    raise
                state = 'the cut is not loaded'
            if clock()-start > seconds:
                raise TimeoutError((scene, state))
            time.sleep(.05)

    def capture(self, path, width, height, cel=False):
        """A preview, which makes no take. The manifest is renamed last, so its arrival means the whole batch is in place."""
        manifest = Path(f'{path}.sample.json')
        if manifest.exists() and json.loads(manifest.read_text()).get('preview') is False:
            raise FileExistsError(f'{path} is the photo of a take')
        for end in ['', '.sample.json', '.depth.png', '.semantic.png', '.cel.png']:
            Path(f'{path}{end}').unlink(missing_ok=True)
        self.op('cut.capture', path=str(path), width=width, height=height, cel=cel, preview=True)
        self.wait_file(manifest, 60)
        return json.loads(manifest.read_text())

    def exported(self):
        """How far the export of frames is, or how the last one ended."""
        return json.loads(json.loads(self.op('cut.readiness'))['reports'][0])['export']

    def export(self, folder, width, height, seconds=30, **params):
        """Write a cut as numbered frames and wait until the folder is complete. `seconds` is for each frame."""
        self.op('cut.export', path=str(folder), width=width, height=height, **params)
        done, since = 0, clock()
        while (now := self.exported())['state'] == 'running':
            if now['done'] != done:
                done, since = now['done'], clock()
            if clock()-since > seconds:
                raise TimeoutError(now)
            time.sleep(.2)
        if now['state'] != 'complete':
            raise RuntimeError(now)
        return now


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    out = parser.parse_args().out.resolve()
    if (out/'profile').exists():
        # Keep the scenes, and only take the extension that was built last.
        install_extension(out/'profile')
    else:
        (create_profile(out/'profile')/'assets/scenes/empty.bsn').write_text(EMPTY)
    print(out/'profile')


if __name__ == '__main__':
    main()
