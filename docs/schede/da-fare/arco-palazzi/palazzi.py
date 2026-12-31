# palazzi.py: isolato coi pilastri e Poste, muro per muro, dalle riprese di rimini3dproject2027 (31/12/2026)
import json,math
import sys; P=(sys.argv[1] if len(sys.argv)>1 else 'data/osm/')+'correzioni.json'
C=json.load(open(P))
FONTE=" MURI RILETTI (31/12/2026) sulle riprese di rimini3dproject2027 (non sono nella repo), raddrizzate muro per muro: "
r=C['relation/2970624']; ala,cor=r['case'][0],r['case'][1]
BRUNO='#6d5753'; TAP='#7b625a'
def f(a,b,c,w,giu,ring=False): return f'finestra@{a:g}:{b:g}-{c:g}x{w:g}'+(' ringhiera' if ring else '')+(' tapparella' if giu else ' #6a4c3b')
# --- l'ala che sporge: 5 finestre per piano (1+2+2)
ax=[1.77,4.25,6.1,8.3,10.1]
ala['persiane']=TAP
m=ala['muri']; m['finiture']='#e6dfd8'; m['fasce']='13.3-13.42x0.08; 14.45-15.18x0.3'
m['fronte']='; '.join([f'zona@6:13.42-14.45x12 intonaco {BRUNO}']+[f(a,6.75,8.27,1.0,i==3) for i,a in enumerate(ax)]+[f(a,9.2,11.65,1.06,i not in(1,2),True) for i,a in enumerate(ax)]+[f'finestra@{a:g}:13.55-14.35x{w:g}' for a,w in ((1.7,2.6),(5.6,2.7),(8.75,1.1),(10.65,.95))])
m['destra']='; '.join([f'zona@5:13.42-14.45x10 intonaco {BRUNO}']+[f(a,6.75,8.27,1.0,True) for a in (6.85,8.85)]+[f(a,9.2,11.65,1.06,True,True) for a in (6.85,8.85)]+['finestra@7.9:13.55-14.35x2.2'])
m['portico']['fronte']='pilastro@3.45; pilastro@7.5; pilastro@11.65; pavimento@0.12; aperto@inizio; aperto@fine; vetrina@1.9:0.3-3.4x2.4; vetrina@5.5:0.3-3.4x3.1; vetrina@9.5:0.3-3.4x3.1'
ala['_nota']="L'ala che sporge su largo Giulio Cesare. MISURATO: il contorno (mappa)."+FONTE+"cinque finestre per piano (assi a 1,77, 4,25, 6,1, 8,3 e 10,1 m dall'angolo interno, larghe 1,0-1,06; ± 0,1 m), le stesse quote del corpo sul largo; attico di pannelli bruni con finestre a nastro; tre pilastri (3,45, 7,5, 11,65); in testa due finestre strette per piano verso il fondo. Le tapparelle sono su e giù come in quelle riprese. STIMA: larghezza delle vetrine in fondo al portico. DA FOTOGRAFARE: il retro. Si percorre fino all'uscita in testa (way/1571245506)."
# --- il corpo a L
import math as _m
lat0,lon0=44.0607998,12.5676146; ex=111320*_m.cos(_m.radians(lat0)); ny=110950
_C=((12.5711188-lon0)*ex,(44.0569454-lat0)*ny); _b=_m.radians(143.7); _n=(_m.sin(_b),_m.cos(_b)); _r=(-_n[1],_n[0])
def ll(u,w): x=_C[0]+_r[0]*u+_n[0]*(w+2.05); y=_C[1]+_r[1]*u+_n[1]*(w+2.05); return [round(lat0+y/ny,7),round(lon0+x/ex,7)]
cor['pianta']=[ll(*q) for q in ((.6,-76.9),(3.46,-44.12),(4.46,-44.21),(43.61,-46.17),(43.03,-57.67),(16.17,-56.31),(15.66,-57.23),(17.3,-76.6),(18.2,-78.4),(17.9,-81.4),(6.2,-80.7),(6.4,-76.9))]
m=cor['muri']; m['fasce']='13.3-13.42x0.08; 14.45-15.18x0.3'; m['finiture']='#e6dfd8'
def coppie(a,b,p,n,basse_su,alte_su,ring=True):
    o=[]
    for k in range(n):
        for q,s in ((0,a),(1,b)):
            o.append(f(s+p*k,6.72,8.24,1.02,(k,q) not in basse_su)); o.append(f(s+p*k,9.15,11.6,1.02,(k,q) not in alte_su,ring))
    return o
m['fronte']='; '.join([f'zona@16:13.42-14.45x32 intonaco {BRUNO}']+coppie(2.16,3.88,4.34,7,(),((6,0),(5,0)))+['finestra@3.02+4.34*7:13.55-14.35x3.5 tapparella'])
m['destra']='; '.join([f'zona@16.45:13.42-14.45x32.9 intonaco {BRUNO}']+coppie(2.04,3.73,4.84,6,((2,0),(2,1),(3,0),(5,1)),((0,0),(0,1),(1,0),(1,1),(2,0)))+[f(2.04+4.84*6,6.72,8.24,1.02,False),f(2.04+4.84*6,9.15,11.6,1.02,True,True)]+['finestra@2.9+4.84*6:13.55-14.35x3.9 tapparella; pluviale@5.65:5.3-13.3 #d8cfc7'])
m['sinistra']='; '.join([f'zona@2.6:13.42-14.45x5.2 intonaco {BRUNO}']+[f(a,6.72,8.24,1.02,True) for a in (7.5,9.3,12.9,14.7)]+[f(a,9.15,11.6,1.02,True,True) for a in (7.5,9.3,12.9,14.7)]+['vetrina@7.6:0-3.4x2.6; vetrina@11.4:0-3.4x2.6'])
m['zoccolo:sinistra']='4.75 #cfc8bb'
m['portico']['fronte']=m['portico']['fronte'].replace('ringhiera@inizio','aperto@inizio')
cor['persiane']=TAP
cor['_nota']=cor['_nota'].replace("la testata verso la via laterale (liscia), ","")+FONTE+"vale quello che era misurato (finestre entro 10 cm); in più tapparelle su e giù una per una, attico di pannelli bruni con le finestre a nastro chiuse, cornicione largo che sporge circa 30 cm (STIMA), testata verso la via laterale: 5,4 m lisci, poi due coppie di finestre (assi a 7,5, 9,3, 12,9 e 14,7 m dallo spigolo, ± 0,2) e il piano terra rivestito di marmo con due vetrine (STIMA la loro misura)."
# --- Poste
p=C['way/223827931']; w,b=p['case'][0],p['case'][1]
V='vetrata@{a}:5.88-9.36x{l}; vetrata@{a}:9.86-13.72x{l}'
w['muri']['fronte']=V.format(a='3.54+4.5*2',l='1.82'); w['muri']['sinistra']='cieco'
w['muri']['portico']['fronte']='pilastro@0.3; pilastro@2.45; pilastro@6.95; aperto@inizio; aperto@fine'
w['_nota']="L'ala che sporge su largo Giulio Cesare. MISURATO: il contorno (mappa), il pavimento a livello del largo (terreno della Regione)."+FONTE+"due finestre per piano (assi a 3,54 e 8,05 m dallo spigolo in testa, larghe 1,8; ± 0,1 m), tre pilastri, testa liscia. STIMA: quote del portico e delle fasce, prese dal resto del palazzo. DA FOTOGRAFARE: il retro. Si percorre fino all'uscita in testa (way/1571245512)."
b['muri']['destra']=V.format(a='6.8+4.35*6',l='1.95')+'; finestra@7.7+4.35*5:2.95-4.4x3.4'
b['muri']['portico']['fronte']=b['muri']['portico']['fronte'].replace('ringhiera@fine','aperto@fine')
b['muri']['zoccolo:destra']='0.9 #c9c0b2'
b['_nota']=b['_nota'].replace("DA FOTOGRAFARE: il lato su via Castracane (liscio), il cortile, la testata.","DA FOTOGRAFARE: il cortile.")+FONTE+"il lato su via Castracane: 5,2 m lisci in testa, poi sei finestre per piano (la prima a 6,8 m dallo spigolo, una ogni 4,35, larghe 1,95; ± 0,2 m) e sotto un muro d'intonaco con finestre a nastro da 2,95 a 4,4 m, sopra uno zoccolo di travertino."
open(P,'w').write(json.dumps(C,ensure_ascii=False,indent=2)+'\n')
