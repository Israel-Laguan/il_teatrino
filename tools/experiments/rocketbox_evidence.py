"""Capture actual offscreen Jackdaw images, inspect provenance, assemble sheets and MP4s."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time

from PIL import Image, ImageDraw, ImageFont
import numpy as np
from tools.experiments.rocketbox_lab import Editor, OUT, generate, SCENES

def capture(ed, name, t, output, size=(960,540), attempt=0):
    output.parent.mkdir(parents=True,exist_ok=True)
    for old in [output, output.with_suffix('.png.sample.json')]:
        old.unlink(missing_ok=True)
    ed.client.op('cut.apply',name=name,t=float(t))
    ed.client.op('cut.capture',path=str(output),width=size[0],height=size[1],preview=True)
    deadline=time.monotonic()+40
    while time.monotonic()<deadline and ed.proc.poll() is None:
        if output.exists() and output.read_bytes().endswith(b'IEND\xaeB`\x82'):
            with Image.open(output) as img:
                assert img.size==size
                if np.asarray(img.convert('RGB')).std(axis=(0,1)).max()<.1:
                    if attempt>=3:
                        raise RuntimeError(f'Empty capture: {name}')
                    return capture(ed,name,t,output,size,attempt+1)
            ed.client.op('cut.write_provenance',path=str(output))
            path=output.with_suffix('.png.provenance.json')
            meta=json.loads(path.read_text())
            assert meta['cut']['name']==name and abs(meta['cut']['t']-t)<1e-4
            stamp=output.with_suffix('.png.sample.json')
            if stamp.exists():
                meta['capture']=json.loads(stamp.read_text())
                assert abs(meta['capture']['t']-t)<1e-4 and meta['capture']['cut']==name
            meta['png_sha256']=hashlib.sha256(output.read_bytes()).hexdigest()
            meta['scene_sha256']=hashlib.sha256((SCENES/(name+'.bsn')).read_bytes()).hexdigest()
            path.write_text(json.dumps(meta,indent=2))
            return
        time.sleep(.015)
    raise TimeoutError((name,output))


def sheet(folder,title,labels,cols=2):
    w,h=640,360
    sheet=Image.new('RGB',(w*cols,(h+42)*((len(labels)+cols-1)//cols)+60),'#141922')
    draw=ImageDraw.Draw(sheet)
    draw.text((18,14),title,fill='#eeeeee',font=ImageFont.truetype('DejaVuSans.ttf',24))
    for i,(name,label) in enumerate(labels):
        x,y=i%cols*w,60+i//cols*(h+42)
        with Image.open(folder/(name+'.png')) as im:
            sheet.paste(im.convert('RGB').resize((w,h),Image.Resampling.LANCZOS),(x,y))
        draw.text((x+16,y+h+8),label,fill='#b4dfde',font=ImageFont.truetype('DejaVuSans.ttf',19))
    sheet.save(folder/(title.split()[0]+'.jpg'),quality=94)

def shoot(folder, names, movies=False):
    ed=Editor(folder)
    try:
        for name in names:
            print('Opening',name,flush=True)
            n={'cast':4}.get(name,int(name[5:]) if name.startswith('after') else int(name[6:]) if name.startswith('before') else 1)
            ed.open(name,n)
            metric=ed.measure(18)
            print(metric['graphs'], metric.get('lod',[])[:2],flush=True)
            capture(ed,name,.45,folder/(name+'.png'))
            if name=='hands':
                for digit in ['index','middle','ring','little']:
                    ed.client.op('hand.finger',entity='Actor0',side='right',finger=digit,base=65.,middle=65.,tip=40.,history=True)
                capture(ed,name,.45,folder/'gesture.png')
            if movies and name in ['fade','stationary','travel','dolly','expression','hands','after100']:
                frames=folder/name
                for i in range(31):
                    capture(ed,name,i/30,frames/f'{i:03}.png')
                subprocess.run(['ffmpeg','-loglevel','error','-y','-framerate','15','-i',str(frames/'%03d.png'),
                                '-c:v','libx264','-crf','16','-pix_fmt','yuv420p','-movflags','+faststart',str(folder/f'{name}.mp4')],check=True)
    finally:
        ed.close()


if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--movies',action='store_true')
    ap.add_argument('--label',default='evidence')
    ap.add_argument('names',nargs='*')
    args=ap.parse_args()
    generate(True)
    folder=OUT/args.label
    shoot(folder,args.names or ['original','mid','full','high','low','cinematic','portrait','expression','fade','mask','stationary','travel','cast','hands','contact','seating','dolly','before100','after100'],args.movies)
    if not args.names:
        sheet(folder,'Quality and material comparison',[('original','Original mid'),('mid','Optimized mid'),('full','Full'),('high','High'),('low','Low'),('cinematic','Full face and high textures')])
        sheet(folder,'Direction in Jackdaw',[('portrait','Neutral'),('expression','Smile and gaze'),('hands','Body animation'),('gesture','Finger offsets'),('cast','Adult and child proportions'),('contact','Hand and foot targets')])
        sheet(folder,'Motion and crowd comparison',[('fade','Idle to wave'),('mask','Masked upper-body layer'),('stationary','Walk in place'),('travel','Native travel'),('before100','100 actors before'),('after100','100 actors after')])
