"""Live integration checks using disposable copies of the authored scenes."""
from tools.experiments.rocketbox_lab import Editor, OUT, MODELS, memory
import json
import time
import numpy as np

folder=OUT/'integration'
ed=Editor(folder)
report={}
try:
    ed.open('mid',1)
    client=ed.client
    def snapshot(t=.3):
        client.op('cut.apply',name='mid',t=t)
        ed.measure(6)
        path=folder/'state'
        client.op('cut.write_provenance',path=str(path))
        return json.loads(path.with_suffix('.provenance.json').read_text())['poses'][0]['character']
    base=snapshot()
    for t in [.8,0.,1.,.22,.91]:
        snapshot(t)
    repeated=snapshot()
    report['seek_error']=max(float(np.abs(np.array(m)-repeated['world_matrices'][k]).max()) for k,m in base['world_matrices'].items())
    assert report['seek_error']<1e-5
    client.op('character.select',entity='Actor0')
    client.op('face.set',entity='Actor0',weights='JawOpen=0.7',history=True)
    assert snapshot()['face']=='JawOpen=0.7'
    client.call('call_operator',id='history.undo',history=False)
    assert snapshot()['face']==''
    client.call('call_operator',id='history.redo',history=False)
    assert snapshot()['face']=='JawOpen=0.7'
    report['history']=True
    client.call('save_scene')
    time.sleep(.4)
    assert 'JawOpen=0.7' in (ed.path.parent/'assets/scenes/rocketbox/lab/mid.bsn').read_text()
    report['saved']=True
    cycles=report['cycles']=[]
    for _ in range(20):
        ed.open('after10',10)
        ed.open('empty',0)
        stats=ed.measure(15)
        cycles.append(dict(memory(ed.proc.pid),**{k:stats[k] for k in ('graphs','players','meshes','images','materials')}))
    previews=report['previews']=[]
    for scene in sorted((ed.path.parent/'assets/scenes/rocketbox').glob('*.bsn')):
        client.call('open_scene',path='scenes/rocketbox/'+scene.name)
        for i in range(40):
            try:
                client.op('cut.apply',name=scene.stem,t=.45)
                if ed.measure(5)['bound']==scene.read_text().count('IlTeatrinoTrack'):
                    break
            except RuntimeError:
                time.sleep(.05)
        else:
            raise RuntimeError(scene.name)
        previews.append(scene.stem)
finally:
    (folder/'verification.json').write_text(json.dumps(report,indent=2))
    ed.close()
