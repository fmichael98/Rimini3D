# largo.py [cartella]: largo Giulio Cesare: edicola, aiuole di fiori, strisce, marciapiede delle Poste
import json,math,sys
D=sys.argv[1] if len(sys.argv)>1 else 'data/osm/'
lat0,lon0=44.0607998,12.5676146; ex=111320*math.cos(math.radians(lat0)); ny=110950
C=((12.5711188-lon0)*ex,(44.0569454-lat0)*ny); b=math.radians(143.7); n=(math.sin(b),math.cos(b)); r=(-n[1],n[0])
def ll(u,w): x=C[0]+r[0]*u+n[0]*(w+2.05); y=C[1]+r[1]*u+n[1]*(w+2.05); return [round(lat0+y/ny,7),round(lon0+x/ex,7)]
c=json.load(open(D+'correzioni.json')); p=json.load(open(D+'pavimentazioni.json'))
F="Visto nelle riprese di rimini3dproject2027 (31/12/2026; non sono nella repo). "
c['way/1150581810']={'_cosa':"Edicola di largo Giulio Cesare",'_nota':"Alta 3,6 m: è la mediana del rilievo della Regione (data/regione/edifici.json.gz); il 90° percentile (8,9 m), che il lettore prenderebbe, misura la chioma dell'albero accanto. "+F+"Chiosco ottagonale di metallo verde scuro col tetto a spicchi e la lanterna in cima; attorno tende crema (non fatte).",'height':3.6,'building':'kiosk','building:colour':'#33493f','roof:shape':'pyramidal','roof:colour':'#4d5f55'}
# aiuole tonde: anello di fiori gialli, dentro ciuffi e fiori bassi
A={'way/1597414463':(28.8,-13.1,4.5,'#e2bf1e','#9aa06a'),'way/1597414464':(30.4,15.4,6.1,'#a93a3a','#c7a63a'),'way/1597414465':(-28.55,-11.2,5.95,'#e2bf1e','#b9bfa0'),'way/1116943551':(-27.4,16.6,5.3,'#a93a3a','#c7a63a')}
for i,(k,(u,w,R,fuori,dentro)) in enumerate(A.items(),1):
    g=lambda q,m=20:[ll(u+q*math.cos(2*math.pi*j/m),w+q*math.sin(2*math.pi*j/m)) for j in range(m)]
    a=g(R-.75); c[f'nuovo/arco-aiuola-{i}-orlo']={'_cosa':"Anello di fiori attorno all'aiuola tonda nel prato dell'Arco",'_nota':F+f"Il posto è quello dell'aiuola della mappa ({k}). STIMA: larghezza dell'anello (1,3 m) e altezza. I fiori cambiano con la stagione: gialli verso la città a giugno, rossi verso il Borgo ad agosto.",'punti':a+[a[0]],'barrier':'hedge','width':1.3,'height':0.34,'colour':fuori}
    a=g(R-1.9); c[f'nuovo/arco-aiuola-{i}-dentro']={'_cosa':"Fiori e ciuffi in mezzo all'aiuola tonda nel prato dell'Arco",'_nota':F+"STIMA: altezza.",'punti':a+[a[0]],'natural':'shrubbery','habit':'tufts','height':0.5,'colour':dentro}
q=p['arco-d-augusto']; q['fasce']=[x for x in q['fasce'] if x.get('pietra')!='vernice']
S=[(ll(6.3,w),ll(10.0,w)) for w in (-24.1,-25.05,-26.0,-26.95,-27.9,-28.85,-29.8)]+[(ll(-7.6,w),ll(-11.2,w)) for w in (-24.1,-25.05,-26.0,-26.95,-27.9,-28.85,-29.8)]+[(ll(u,-33.2),ll(u,-36.7)) for u in (-3.6,-2.2,-.8,.6)]
q['fasce']+=[{'da':a,'a':b_,'larga':0.5,'pietra':'vernice'} for a,b_ in S]
q['_fonte']+=" Strisce pedonali dipinte sui cubetti e sulla spina: contate nelle riprese di rimini3dproject2027 (sette, sette e quattro), posto dall'ortofoto (±0,4 m)."
def anello(L): a=[ll(*q) for q in L]; return a+[a[0]]
for k,L in (('nuovo/largo-sosta-nord-est',[(9.95,-29.7),(37.1,-29.7),(36.9,-45.2),(10.4,-43.9)]),('nuovo/largo-sosta-sud-ovest',[(-11.25,-29.7),(-41.4,-29.7),(-41.8,-41.2),(-11.6,-42.3)])):
    c[k]={'_cosa':"Largo Giulio Cesare, il piazzale di sosta: asfalto fino al portico. DA DISEGNARE SU OPENSTREETMAP.",'_nota':F+"Asfalto grigio con crepe e rappezzi, dalla strada al piede dei portici: la mappa disegna solo i posti. Contorno: muri della mappa e bordo della strada (±0,5 m).",'punti':anello(L),'amenity':'parking','surface':'asphalt'}
c['nuovo/poste-marciapiede']={'_cosa':"Marciapiede davanti alle Poste sul corso d'Augusto. DA DISEGNARE SU OPENSTREETMAP.",'_nota':F+"Lastre grigie lisce fra il muretto del portico e un cordolo chiaro; poi la sosta su cubetti. STIMA: largo 2,3 m (±0,3).",'highway':'pedestrian','area':'yes','surface':'paving_stones','paving_stones:pattern':'running_bond','surface:colour':'#8b8c90','surface:colour:seen':'ground','punti':anello([(-8.7,-43.0),(-6.4,-43.0),(-7.55,-76.6),(-9.9,-76.6)])}
q['fasce'].append({'da':ll(-6.3,-43.0),'a':ll(-7.45,-76.6),'larga':0.2})
def scala(k,L):
    c[k]['scale']=[{'_nota':F+t,'da':ll(*a),'a':ll(*b_),'gradini':g,'pedata':pe,'alzata':al,'colore':col,'di':'marmo'} for t,a,b_,g,pe,al,col in L]
scala('relation/2970624',[("Scala in testa al portico, dal corso: sette gradini contati, larghezza fra il pilastro e il muro di marmo. STIMA: pedata.",(6.95,-78.75),(2.7,-78.75),7,.33,.178,'#cfc8ba')])
scala('way/223827931',[("Scala in testa al portico delle Poste, verso via Castracane: sette gradini contati, larghezza fra il pilastro e il muro di pietra. STIMA: pedata.",(-10.35,-78.25),(-14.95,-78.25),7,.33,.167,'#bdb5a6')])
c['relation/2970624']['ringhiere']=[{'linea':[ll(2.75,-78.7),ll(2.75,-76.4)]},{'linea':[ll(6.8,-78.7),ll(6.8,-76.4)]}]
c['way/223827931']['ringhiere']=[{'linea':[ll(-10.4,-78.2),ll(-10.4,-75.9)]}]
json.dump(c,open(D+'correzioni.json','w'),ensure_ascii=False,indent=2); open(D+'correzioni.json','a').write('\n')
open(D+'pavimentazioni.json','w').write(json.dumps(p,ensure_ascii=False,indent=1)+'\n')
