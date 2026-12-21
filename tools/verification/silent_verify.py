"""Run against a disposable copy of the silent_lab scenes."""
from tools.experiments.silent_lab import Editor, capture, folder, json, generate, sheet
import subprocess
from tools.experiments.rocketbox_lab import memory
generate()
ed=Editor(folder/'verify')
try:
 for name in ['hold_baton','hold_phone']:
    ed.open(name,1)
    capture(ed,name,.5,folder/(name+'.png'))
 for i in [0,1]:
    name=f'acting{i}full'
    ed.open(name,1)
    def state():
        ed.measure(6)
        path=folder/'verify/state.json'
        ed.client.op('face.inspect',entity='Actor0',path=str(path))
        return json.loads(path.read_text())
    def seek(f):
        ed.client.op('cut.apply',name=name,frame=float(f))
        return state()
    a=seek(38)
    assert len(a['faces'][0]['names'])==175
    seek(98);seek(0)
    assert a['faces']==seek(38)['faces']
    ed.client.op('performance.set_keyframe',entity='Actor0',channel='HB_12_TongueUp',frame=38.,weight=.75,history=True)
    b=state()
    assert b['performance']!=a['performance']
    ed.client.call('call_operator',id='history.undo',history=False)
    assert state()['performance']==a['performance']
    ed.client.call('call_operator',id='history.redo',history=False)
    assert state()['performance']==b['performance']
    ed.client.call('save_scene')
    assert 'HB_12_TongueUp' in (ed.path.parent/f'assets/scenes/rocketbox/lab/{name}.bsn').read_text()
    ed.client.op('performance.load',entity='Actor0',json=json.dumps(dict(gaze='camera',tracks={'AU_12_LipCornerPuller':[[0,.8]],'HB_12_TongueUp':[[0,.5]],'JawOpen':[[0,.35]]})))
    capture(ed,name,.5,folder/f'extended{i}.png')
    print(name,'passed',flush=True)
 for count in [1,10,25,50]:
    ed.open('silent'+str(count),count)
    ed.measure(30,True)
    data=ed.measure(120,True)
    data.update(memory(ed.proc.pid))
    (folder/f'verify/crowd{count}.json').write_text(json.dumps(data))
 for name in ['acting_wave','acting_walk','acting_cmu','hold_baton','hold_phone']:
    ed.open(name,1)
    for j in range(31):
        capture(ed,name,j/30,folder/name/f'{j:03}.png',(640,360))
    subprocess.run(['ffmpeg','-loglevel','error','-y','-framerate','7.5','-i',str(folder/name/'%03d.png'),'-pix_fmt','yuv420p',str(folder/(name+'.mp4'))],check=True)
    print(name,flush=True)
finally:
 ed.close()
