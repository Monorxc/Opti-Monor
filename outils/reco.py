"""Ce que fait Windows avec la valeur Shell d'une personne : reco.py <sortie> <prog> <lot> <délai>"""
from session import *
import faulthandler; LOT=sys.argv[3]; faulthandler.dump_traceback_later(int(sys.argv[4]),exit=True,file=sys.stderr); LIMITE=time.time()+int(sys.argv[4])-60
def cas(nom,shell,attente=14,suite=None,genre='1'):
    if time.time()>LIMITE-60: return dire('plus le temps :',nom)
    titre(nom); dire('Shell =',shell,'->',dedans('shell',shell,genre)); fermer_session(); marques()
    d=time.time(); h,_=ouvrir_session()
    if not h: verifier(nom+' : session ouverte',False); return
    time.sleep(attente); e=montrer(nom); photo_session(nom.split()[0]); arbre(d); dire('démarrages',marques(),'| valeur',dedans('lire',WL,'Shell')); suite and suite(e); return e
revenu=lambda e: verifier('la barre et le bureau de Windows sont là',e['barre'] and e['barre'][0].lower()=='explorer.exe' and e['interface'],(e['barre'],e['interface']))
preparer(); d=time.time(); h,_=ouvrir_session(150); verifier("une vraie session s'ouvre",h)
if not h: bilan(); fin(); os._exit(0)
dire(sessions()); time.sleep(35); montrer('première ouverture, Windows normal'); photo_session('0-normal'); arbre(d,30)
dire('Defender',ps1('Get-MpComputerStatus | Select AMRunningMode,RealTimeProtectionEnabled,AMProductVersion | Format-List')[:300])
if LOT=='a':
    poser_marques(); cas('1-normal avec marques','-',50); dire('clés de session',dedans('sous',R_+rf'\Explorer\SessionInfo\{la_session()}'))
    def absent(e):
        dire('Explorateur ouvert à la main, la valeur nommant un autre programme'); dedans('lancer','explorer.exe'); time.sleep(10); revenu(montrer('ouvert')); photo_session('2b-explorateur'); dire('démarrages',marques(),dedans('sous',R_+rf'\Explorer\SessionInfo\{la_session()}'))
        dire('arrêt net de cet Explorateur (code 5)',dedans('tuer','explorer.exe','5')); t=time.time(); time.sleep(8); montrer('après'); arbre(t-9)
        dire('Ctrl+Maj+Échap',dedans('touches','11','10','1B')); time.sleep(5); montrer('après Ctrl+Maj+Échap')
    cas('2-absent',r'C:\absent\Depart.exe',14,absent)
    def retire(e):
        dedans('shell','-'); dedans('tuer','explorer.exe','1'); time.sleep(3); dedans('lancer','explorer.exe'); time.sleep(10); revenu(montrer('valeur retirée, Explorateur ouvert à la main'))
    cas('3-absent virgule explorer',r'"C:\absent\Depart.exe",explorer.exe',14,retire)
    L=lambda exe: f'cmd.exe /d /c "{exe}" || (reg.exe delete "HKCU\\{WL}" /v Shell /f & start explorer.exe)'
    cas('4-ligne de secours absent',L(X+r'\Absent.exe'),20,revenu)
    cas('5-ligne de secours sans retirer la valeur',f'cmd.exe /d /c "{X}\\Absent.exe" || start explorer.exe',20,revenu)
else:
    L=lambda exe: f'cmd.exe /d /c "{exe}" || (reg.exe delete "HKCU\\{WL}" /v Shell /f & start explorer.exe)'
    poser_marques()
    dire(programme(X+r'\Depart.exe',r'File.AppendAllText(@"C:\essai-session\marques\Depart.txt","x ");Thread.Sleep(600000);return 0;'))
    def tue(e): dire(dedans('tuer','Depart.exe','1')); time.sleep(12); revenu(montrer('Depart arrêté de force'))
    cas('6-présent seul',X+r'\Depart.exe',14,lambda e: (dedans('tuer','Depart.exe','5'),time.sleep(6),montrer('arrêté, code 5'),arbre(time.time()-9)))
    cas('7-ligne de secours présent',L(X+r'\Depart.exe'),14,tue)
    dire(programme(X+r'\Tient.exe',r'File.AppendAllText(@"C:\essai-session\marques\Tient.txt","x ");IntPtr f=CreateWindowExW(0,"Static","essai",0,0,0,10,10,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);File.AppendAllText(@"C:\essai-session\marques\Tenu-"+SetShellWindow(f)+".txt","x ");Thread.Sleep(9000);return 0;'))
    def tient(e): t=time.time(); dedans('tuer','Tient.exe','5'); time.sleep(8); montrer("l'interface arrêtée net, code 5"); arbre(t-1); dire('démarrages',marques())
    cas("8-tient l'interface",X+r'\Tient.exe',4,tient)
    cas("9-tient l'interface, ligne de secours",L(X+r'\Tient.exe'),4,tient)
    dire('interdit',cmd('icacls',X+r'\Depart.exe','/deny',QUI+':(X)')); cas('10-ligne de secours refusé',L(X+r'\Depart.exe'),20,revenu); cmd('icacls',X+r'\Depart.exe','/remove:d',QUI)
    open(X+r'\Abime.exe','wb').write(b'MZ abime'); cas('11-ligne de secours abîmé',L(X+r'\Abime.exe'),20,revenu)
dedans('shell','-'); fermer_session(); bilan(); fin(); os._exit(0)
