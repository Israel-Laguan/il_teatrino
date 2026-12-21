"""Generate dedicated silent scenes and collect real editor captures."""
import json, re, sys, subprocess
from tools.experiments.rocketbox_lab import Editor, OUT, SCENES, memory, profile, scene, MODELS
from tools.experiments.rocketbox_evidence import capture, sheet
import numpy as np
from tools.canonicalize.import_rocketbox import load_asset
from tools.paths import REPO_ROOT

folder=OUT/'silent'
actors=['Female_Adult_01','Male_Adult_01']
score=dict(version=1,durationSec=4,tracks=dict(
 happy=[[0,0],[45,.85],[90,0]],gazeX=[[0,0],[12,.5],[48,.5],[60,-.5],[90,0]],
 BrowOuterUpLeft=[[0,0],[38,0],[48,.8],[56,0]],autoBlink=[[0,1]],saccade=[[0,1]],
 pointR=[[0,0],[30,0],[48,1],[65,0]],fistL=[[0,0],[60,.8],[90,0]]),
 visemes=[dict(startSec=round(.67+i*.18,3),endSec=round(.85+i*.18,3),viseme=k,weight=.8)
 for i,k in enumerate('PP aa nn E FF O DD I PP U SS aa'.split())])

def generate():
 from tools.generators.gen_canonical_v1 import build_rigid_prop_glb
 build_rigid_prop_glb(MODELS/'acting_phone.glb','Phone',[([0,0,0],[.072,.012,.146],None),([0,.007,0],[.062,.003,.128],None)],[.11,.17,.25,1.],dict(schema=1,kind='prop',socket='hand_r'))
 for kind,path,half,z in [('baton','canonical/prop_baton.glb',[.015,.015,.18],.16),('phone','rocketbox/acting_phone.glb',[.036,.006,.073],0.)]:
    span=.085 if kind=='baton' else .038
    grip=dict(path='models/'+path,half=half,position=[-z,1.21,.32],rotation=[0,90,0],L=[0,0,z+span],R=[0,0,z-span])
    keys=[[0,0],[30,1],[90,1],[120,0]]
    spec=dict(version=1,grip=grip,tracks=dict(gripL=keys,gripR=keys,gazeY=[[0,-.4]],happy=[[0,.4]]))
    path,clip,extra=profile(actors[0],'idle',lod='mid',performance=json.dumps(spec))
    scene('hold_'+kind,[(path,clip,(0,0,0),4.,0.,extra)],(0,1.3,1.32),(0,1.26,.2))
 for i,actor in enumerate(actors):
    y=[1.56,1.66][i]
    for level in ['mid','full']:
        path,clip,extra=profile(actor,'idle',lod=level,performance=json.dumps(score,separators=(',',':')))
        scene('acting'+str(i)+level,[(path,clip,(0,0,0),4.,0.,extra)],(0,y,.68),(0,y,0))
 for motion in ['wave','walk','cmu']:
    spec=dict(score,tracks=dict(score['tracks'],victoryR=[[0,0],[68,0],[80,1],[105,0]]))
    path,clip,extra=profile(actors[0],motion if motion!='cmu' else 'idle',lod='mid',in_place=True,performance=json.dumps(spec))
    if motion=='cmu':
        clip='cmu-female.glb#Animation0'
        extra=extra.replace('clip: "idle"','clip: ""')
    scene('acting_'+motion,[(path,clip,(0,0,0),4.,0.,extra)],(0,1.48,1.88),(0,1.38,0),end=(0,1.48,6.) if motion=='cmu' else None)
 for count in [1,10,25,50]:
    text=(SCENES/f'after{count}.bsn').read_text()
    tag='il_teatrino::humanoid::IlTeatrinoCharacter {'
    (SCENES/f'silent{count}.bsn').write_text(text.replace('after'+str(count),'silent'+str(count)).replace(tag,tag+' performance: '+json.dumps(json.dumps(score))+','))
def run():
 ed=Editor(folder)
 try:
    for kind in ['baton','phone']:
        name='hold_'+kind
        ed.open(name,1)
        capture(ed,name,.5,folder/(name+'.png'))
    for count in [1,10,25,50]:
        ed.open('silent'+str(count),count)
        ed.measure(30,True)
        data=ed.measure(120,True)
        data.update(memory(ed.proc.pid))
        print(count,np.percentile(data['frames_ms_animation_ms'],[50,95],axis=0),flush=True)
        (folder/f'crowd{count}.json').write_text(json.dumps(data))
    for i,actor in enumerate(actors):
        name='acting'+str(i)+'mid'
        ed.open(name,1)
        def load(v):
            ed.client.op('performance.load',entity='Actor0',json=json.dumps(v))
        ed.client.op('face.inspect',entity='Actor0',path=str(folder/f'profile{i}.json'))
        for frame in range(61):
            capture(ed,name,frame/60,folder/f'movie{i}/{frame:03}.png',(512,512))
        subprocess.run(['ffmpeg','-loglevel','error','-y','-framerate','15','-i',str(folder/f'movie{i}/%03d.png'),'-pix_fmt','yuv420p',str(folder/f'acting{i}.mp4')],check=True)
        names=load_asset(MODELS/'v2'/(actor+'.mid.glb'))[0]['meshes'][0]['extras']['targetNames']
        presets=re.findall(r'^    \("([a-z_]+)",', (REPO_ROOT/'src/performance.rs').read_text(),re.M)[:20]
        for group,keys in [('emotions',presets),('visemes',names[:15]),('channels',names[15:])]:
            labels=[]
            for raw in keys:
                k=raw.split('_')[-1] if raw.startswith(('AK_','AA_')) else raw
                load(dict(version=1,tracks={k:[[0,1]]}))
                label=f'{i}_{k}'
                capture(ed,name,0.,folder/(label+'.png'),(512,288))
                labels.append((label,k))
            sheet(folder,actor+'_'+group,labels,4)
            from PIL import Image
            Image.open(folder/(actor+'_'+group+'.jpg')).save(folder/(actor+'_'+group+'.png'))
        for level in ['mid','full']:
            name='acting'+str(i)+level
            ed.open(name,1)
            load(dict(tracks={'happy':[[0,.7]],'JawOpen':[[0,.3]]}))
            capture(ed,name,0.,folder/f'{actor}_{level}.png')
 finally:
    ed.close()
if __name__=='__main__':
 generate()
 if '--generate-only' not in sys.argv:run()
