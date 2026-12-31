"""Les cartes devant une fausse base : photos. Le même pilote que sur un bureau invisible."""
from base import *
class DM(C.Structure): _fields_=[('n',W.WCHAR*32),('a',W.WORD),('b',W.WORD),('taille',W.WORD),('c',W.WORD),('champs',W.DWORD),('d',W.DWORD*4),('e',W.WORD*5),('f',W.WCHAR*32),('g',W.WORD),('bits',W.DWORD),('l',W.DWORD),('h',W.DWORD),('i',W.DWORD),('j',W.DWORD),('k',W.DWORD*8)]
def ecran(l,h): d=DM(); d.taille=C.sizeof(DM); d.champs=0x180000; d.l=l; d.h=h; return u.ChangeDisplaySettingsW(C.byref(d),0)
dire('écran',ecran(1920,1080),u.GetSystemMetrics(0),u.GetSystemMetrics(1)); time.sleep(3)
import pilote; pilote.BARRE=os.path.abspath('prog/scenario.exe'); 
for langue in 'fr','en':
    pilote.dedans(langue)
    for f in os.listdir(pilote.ICI):
        if f.endswith('.png'): shutil.move(os.path.join(pilote.ICI,f),os.path.join(SORTIE,langue+'-'+f))
pilote.alarme()
print(open(pilote.JOURNAL,encoding='utf8').read())
