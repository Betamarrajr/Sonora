import aaf2, sys, datetime
out=sys.argv[1]
with aaf2.open(out,"w") as f:
    i=f.header['IdentificationList'][0]
    i['ProductName'].value="Sonora"
    i['CompanyName'].value="Sonora"
    i['ProductVersionString'].value="0.16"
    i['Platform'].value="Windows"
    # Riferimenti deboli usati dal writer: definizioni dei dati e dei contenitori.
    m=f.create.SourceMob("x"); d=f.create.WAVEDescriptor(); d['SampleRate'].value=48000; d['Length'].value=0; d['Summary'].value=b'RIFF'
    d['ContainerFormat'].value=f.dictionary.lookup_containerdef("AAF"); m.descriptor=d
    sl=m.create_timeline_slot(48000); sl.segment=f.create.SourceClip(media_kind='sound',length=0)
    f.content.mobs.append(m)
    f.content.mobs.pop(m.mob_id)
