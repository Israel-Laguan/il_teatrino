"""Real Jackdaw benchmark and capture driver. Source ../matrix-lab/env.sh first."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import numpy as np
from PIL import Image

from tools.paths import WORKSPACE as ROOT

sys.path.insert(0, str(ROOT/'matrix-lab'))
import mcp

PROJECT = ROOT/'demo-project'
SCENES = PROJECT/'assets/scenes/rocketbox/lab'
MODELS = PROJECT/'assets/models/rocketbox'
OUT = PROJECT/'renders/rocketbox'
COUNTS = [1, 10, 25, 50, 100]
clock = time.perf_counter


def vec(x, y, z):
    return f'glam::Vec3 {{ x: {x:.6f}, y: {y:.6f}, z: {z:.6f} }}'


def scene(name, actors, eye, target, end=None, frames=121):
    pieces = []
    for i, (body, clip, position, seconds, offset, extra) in enumerate(actors):
        p = vec(*position)
        pieces.append(f'''#Actor{i}
jackdaw_scene_types::types::GltfSource {{ path: "models/rocketbox/{body}", scene_index: 0 }}
bevy_transform::components::transform::Transform {{ translation: {p} }}
bevy_camera::visibility::Visibility::Inherited
il_teatrino::IlTeatrinoPose {{ preset: "clip", bone_overrides: "" }}
il_teatrino::stage::IlTeatrinoTrack {{
 cut: "{name}", start: {p}, end: {p}, clip: "models/rocketbox/{clip}",
 start_sec: {offset:.7f}, end_sec: {offset+seconds:.7f},
}}{extra}''')
    pieces.append('''#Key
bevy_light::directional_light::DirectionalLight { illuminance: 13000.0 }
bevy_transform::components::transform::Transform {
 rotation: glam::Quat { x: -0.35, y: 0.35, z: 0.14, w: 0.85 },
}''')
    pieces.append(f'''#Shot
il_teatrino::IlTeatrinoCut {{
 name: "{name}", duration_frames: {frames}, notes: "Il Teatrino benchmark",
 start_eye: {vec(*eye)}, end_eye: {vec(*(end or eye))},
 start_target: {vec(*target)}, end_target: {vec(*target)},
 start_fov: 36.0, end_fov: 36.0,
}}''')
    SCENES.mkdir(parents=True, exist_ok=True)
    (SCENES/f'{name}.bsn').write_text('''// jackdaw 0.20.2 | bevy 0.20
#SceneRoot
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Visible
bevy_ecs::hierarchy::Children [
''' + '\n--\n'.join(pieces) + '\n]\n')


def profile(actor,clip,**settings):
    catalog=json.loads((MODELS/'v2/catalog.json').read_text())
    family=catalog['avatars'][actor]['family']
    meta=catalog['clips'][family][clip]
    data=dict(avatar=actor, family=family, clip=clip, speed=1., weight=1., fade=.3, lod='auto',
              near=700.,medium=300.,far=100.,hysteresis=.15)
    data.update(settings)
    component='\nil_teatrino::humanoid::IlTeatrinoCharacter { '+', '.join(f'{k}: {json.dumps(v)}' for k,v in data.items())+' }'
    return 'v2/'+actor+'.mid.glb',f'v2/{family}/'+meta['file'],component


def showcase():
    adult='Female_Adult_01'
    male='Male_Adult_01'
    def cast(actor=adult,clip='idle',pos=(0.,0.,0.),length=2.,**opts):
        model,anim,extra=profile(actor,clip,**opts)
        return model,anim,pos,length,0.,extra
    front=(0.,1.,3.35)
    center=(0.,.9,0.)
    face=(0.,1.58,.76)
    focus=(0.,1.56,0.)
    scene('original',[('Female_Adult_01.mid.canonical.glb','female.glb#Animation0',(0,0,0),2.,0.,'')],front,center)
    for tier in ['full','high','mid','low','cinematic']:
        scene(tier,[cast(lod=tier)],front,center)
    scene('portrait',[cast(lod='cinematic')],face,focus)
    scene('expression',[cast(lod='cinematic',face='MouthSmileLeft=0.95;MouthSmileRight=0.95;JawOpen=0.18',blink=True,gaze_x=.5)],face,focus)
    scene('fade',[cast(clip='wave',previous='idle',transition=.35,fade=.7,once=True,length=3.)],front,center)
    scene('mask',[cast(clip='walk',in_place=True,layer='wave',mask='upper_arm.R,forearm.R,hand.R',weight=.85)],front,center)
    for mode in ['travel','stationary']:
        scene(mode,[cast(clip='walk',in_place=mode=='stationary',length=1.1999,once=True)],(3,1.1,2.8),(0,.9,.6))
    scene('cast',[cast(a,pos=((i-1.5)*1.05,0,0),seed=i+1) for i,a in enumerate([adult,'Female_Child_01','Male_Child_01',male])],(0,1,6),center)
    scene('dolly',[cast()],(0,1,1.9),center,(0,1,19))
    scene('hands',[cast(clip='wave',once=True,length=3.)],(0.,1.45,2.35),(0.,1.35,0.))
    scene('seating',[cast(clip='sit_down_chair',once=True,length=4.9)],(2,1.1,3.3),center)
    scene('standing',[cast(clip='stand_up_chair',once=True,length=3.334)],(2,1.1,3.3),center)
    scene('contact',[cast(contacts='hand.R=-0.45,1.18,0.3;foot.L=0.12,0.10,0.02')],front,center)


def generate(optimized=False):
    if optimized:
        showcase()
    scene('empty', [], (0, 1, 5), (0, 1, 0))
    for count in COUNTS:
        cols = math.ceil(math.sqrt(count*1.65)) if count>1 else 1
        rows = math.ceil(count/cols)
        actors = []
        for i in range(count):
            rig = ('female', 'male')[i % 2]
            pos = ((i % cols - (cols-1)/2)*1.15, 0, -(i//cols)*1.8)
            path = f'{rig.title()}_Adult_01.mid.canonical.glb'
            clip = rig+'.glb#Animation0'
            extra = ''
            if optimized:
                path,clip,extra=profile(rig.title()+'_Adult_01','idle')
            actors.append((path,clip,pos,4.,(i*137 % 100)/30,extra))
        scene(('after' if optimized else 'before')+str(count),actors,
              (0, 1.1+max(0,rows-1)*1.5, max(3.6, cols*1.5)),(0, .9, -(rows-1)*.85))


def memory(pid):
    proc = Path('/proc')/str(pid)
    fields = dict(line.split(':', 1) for line in (proc/'status').read_text().splitlines())
    clients = {}
    for f in (proc/'fdinfo').iterdir():
        try:
            data = dict(l.split(':', 1) for l in f.read_text().splitlines() if l.startswith('drm-'))
        except FileNotFoundError:
            continue
        if 'drm-resident-gtt' in data:
            n,*unit = data['drm-resident-gtt'].split()
            u = unit[0] if unit else 'B'
            clients[data['drm-client-id']] = int(n)*dict(KiB=1024, MiB=1048576, B=1)[u]
    return dict(rss_mib=int(fields['VmRSS'].split()[0])/1024,
                gtt_mib=sum(clients.values())/1048576 if clients else None)


class Editor:
    """Temporary project metadata keeps existing tabs and unsaved edits untouched."""
    def __init__(self, folder):
        folder.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(prefix='it-lab-')
        p = Path(self.temp.name)
        (p/'jackdaw.toml').touch()
        import shutil
        (p/'assets').mkdir()
        shutil.copytree(PROJECT/'assets/scenes/rocketbox',p/'assets/scenes/rocketbox')
        (p/'assets/models').symlink_to(PROJECT/'assets/models')
        (p/'.jackdaw').mkdir()
        layout=json.loads((PROJECT/'.jackdaw/project.json').read_text())
        layout.update(last_open_tabs=['assets/scenes/rocketbox/lab/empty.bsn'],last_active_tab=0)
        (p/'.jackdaw/project.json').write_text(json.dumps(layout))
        import shutil
        config=p/'config'
        config.mkdir()
        for f in ['extensions.json','trusted_publishers.json','recent.json']:
            shutil.copyfile(ROOT/'config'/f,config/f)
        recent=json.loads((config/'recent.json').read_text())
        recent['projects'][0]['path']=str(p)
        (config/'recent.json').write_text(json.dumps(recent))
        shutil.copytree(ROOT/'data/jackdaw/extensions',p/'data/jackdaw/extensions')
        if bundle:=os.environ.get('LAB_BUNDLE'):
            env=dict(os.environ,JACKDAW_CONFIG_DIR=str(config),XDG_DATA_HOME=str(p/'data'))
            subprocess.run(['jd','extension','install',bundle],env=env,check=True)
        mcp.project=p
        self.path=p/'probe.json'
        self.proc=subprocess.Popen(['jackdaw'],cwd=ROOT/"matrix-lab",env=dict(os.environ,JACKDAW_CONFIG_DIR=str(config),XDG_DATA_HOME=str(p/"data"),JACKDAW_OPEN_PROJECT=str(p), JACKDAW_SKIP_SETUP_CHECK='1', JACKDAW_REMOTE_PORT='15740', JACKDAW_WINDOW_SIZE='1920x1080', RUST_MIN_STACK='33554432'),
                                   stdout=(folder/'editor.log').open('w'),stderr=subprocess.STDOUT)
        try:
            for _ in range(300):
                if self.proc.poll() is not None:
                    raise RuntimeError('Editor exited, inspect editor.log')
                if (p/'.jackdaw/editor.json').exists():
                    time.sleep(1)
                    self.client=mcp.Client()
                    return
                time.sleep(.1)
            raise TimeoutError('editor startup')
        except BaseException:
            self.close()
            raise

    def close(self):
        if hasattr(self,'client'):
            self.client.close()
        self.proc.terminate()
        self.proc.wait(timeout=15)
        self.temp.cleanup()

    def measure(self, frames=1, advance=False):
        self.path.unlink(missing_ok=True)
        self.client.op('performance.sample',path=str(self.path),frames=frames,advance=advance)
        deadline=clock()+max(30,frames*.5)
        while not self.path.exists():
            if clock()>deadline or self.proc.poll() is not None:
                raise TimeoutError('probe')
            time.sleep(.005)
        return json.loads(self.path.read_text())

    def open(self,name,count):
        start=clock()
        print(self.client.call('open_scene',path=f'scenes/rocketbox/lab/{name}.bsn'),flush=True)
        for _ in range(100):
            try:
                self.client.op('cut.apply',name=name,t=0.)
                break
            except RuntimeError:
                time.sleep(.05)
        else:
            raise RuntimeError('scene did not open '+name)
        while clock()-start<45:
            m=self.measure()
            if m['bound']==count and m['cut']==name and (count==0 or m['visible_skinned_primitives']):
                return (clock()-start)*1000
        raise TimeoutError((name,m))


def benchmark(editor, phase,count,folder,frames,warm):
    name=phase+str(count)
    result={'count':count,'initial':memory(editor.proc.pid),'load_ms':editor.open(name,count)}
    editor.measure(30,True)
    result.update(editor.measure(frames,True))
    result['loaded']=memory(editor.proc.pid)
    result['scrub_ms']=[]
    for t in [.5,.1,.99,.33,.2,0.,.25,.75,.5,1.]:
        start=clock()
        editor.client.op('cut.apply',name=name,t=t)
        m=editor.measure()
        assert abs(m['t']-t)<.0001 and m['bound']==count
        result['scrub_ms'].append((clock()-start)*1000)
    result['unload_ms']=[editor.open('empty',0)]
    result['warm_ms']=[]
    for i in range(warm):
        result['warm_ms'].append(editor.open(name,count))
        result['unload_ms'].append(editor.open('empty',0))
    result['end']=memory(editor.proc.pid)
    (folder/f'{name}.json').write_text(json.dumps(result,indent=2))
    print(name, result['version'], round(result['load_ms']),np.percentile(result['frames_ms_animation_ms'],[50,95],axis=0),result['loaded'],flush=True)


if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('phase',choices=['before','after'])
    ap.add_argument('--frames',type=int,default=600)
    ap.add_argument('--warm',type=int,default=10)
    ap.add_argument('--trials',type=int,default=3)
    ap.add_argument('--counts',type=int,nargs='+',default=COUNTS)
    ap.add_argument('--generate-only',action='store_true')
    ap.add_argument('--label',default='bench')
    args=ap.parse_args()
    generate(args.phase=='after')
    if not args.generate_only:
        for trial in range(args.trials):
            for count in args.counts:
                folder=OUT/args.label/args.phase/str(trial)/str(count)
                editor=Editor(folder)
                try:
                    benchmark(editor,args.phase,count,folder,args.frames,args.warm)
                finally:
                    editor.close()
